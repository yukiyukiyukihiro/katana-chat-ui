"""依存データをローカルのCargo.lockに照らし、計測対象の混入を防ぐ。"""
import hashlib
import io
import json
from pathlib import Path
import tarfile
import tempfile
from unittest import TestCase
from unittest.mock import patch

from scripts.verification.cargo_inputs import REGISTRY, git_source, inventory, sha
from scripts.verification.restore_inputs import install, selected, unpack
from scripts.verification.prepare_image import ROOT, project


def tar(rows):
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode='w:gz') as archive:
        for name, value in rows:
            info = tarfile.TarInfo(name)
            info.size = len(value)
            archive.addfile(info, io.BytesIO(value))
    return data.getvalue()


class CargoInputsTests(TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.home = self.root / 'fresh'
        self.lock = self.root / 'Cargo.lock'
        self.sha = hashlib.sha256(b'archive').hexdigest()
        self.lock.write_text(f'''version = 4
[[package]]
name = "shared-lib"
version = "1.2.3+foo"
source = "{REGISTRY}"
checksum = "{self.sha}"
[[package]]
name = "workspace"
version = "0.1.0"
''')
        self.crates, _ = inventory([self.lock, self.lock])
        self.key, = self.crates
        self.cache = 'cargo-seed/registry/cache/index.crates.io-1949cf8c6b5b557f/'

    def test_all_kcu_locks_are_discovered(self):
        from scripts.verification.records import LOCKS
        self.assertEqual({str(p.relative_to(ROOT)) for p in project(ROOT)}, set(LOCKS))

    def test_git_cache_ignores_other_projects_with_same_prefix(self):
        db = self.home / 'git/db'
        expected = db / 'katana-0123456789abcdef'
        expected.mkdir(parents=True)
        (db / 'katana-diagram-0123456789abcdef').mkdir()
        self.assertEqual(git_source(self.home, 'katana'), expected)
        (db / 'katana-1234567890abcdef').mkdir()
        with self.assertRaises(ValueError):
            git_source(self.home, 'katana')

    def test_short_revision_must_match_the_full_locked_commit(self):
        url = 'https://github.com/jrmoulton/understory'
        commit = '2c2abb8c4bd9bcca1168e51cbc614d8cfd2d3910'
        other = self.root / 'git.lock'
        for requested, resolved, expected in ((commit[:12], commit, True), (commit, commit, True),
                                              ('a' * 12, commit, False), (commit[:12], commit[:12], False),
                                              ('master', commit, False)):
            source = f'git+{url}?rev={requested}#{resolved}'
            other.write_text(f'[[package]]\nsource = "{source}"\n')
            if expected:
                self.assertEqual(inventory([self.lock, other])[1], {(url, commit)})
            else:
                with self.assertRaises(ValueError):
                    inventory([self.lock, other])

    def test_portable_layer_restores_only_local_lock(self):
        layer = tar([(self.cache + self.key, b'archive'), (self.cache + 'other-4.crate', b'other')])
        file = self.root / 'inputs.tar'
        file.write_bytes(tar([('manifest.json', json.dumps([dict(Layers=['layer.tar'])]).encode()),
                              ('layer.tar', layer)]))
        with patch('scripts.verification.restore_inputs.project', return_value=[self.lock]):
            with self.assertRaises(ValueError):
                install(file, '1' * 64, self.root, self.home)
            self.assertFalse(self.home.exists())
            self.assertEqual(install(file, sha(file), self.root, self.home), 1)
            self.assertEqual([p.name for p in self.home.rglob('*.crate')], [self.key])
            with self.assertRaises(FileExistsError):
                install(file, sha(file), self.root, self.home)

    def test_changed_or_missing_crate_cannot_be_used(self):
        for i, data in enumerate(([], [(self.cache + self.key, b'tampered')])):
            with self.assertRaises(ValueError):
                unpack(io.BytesIO(tar(data)), self.home / str(i), self.crates, False)

    def test_reject_nonregistry_and_ambiguous_identity(self):
        other = self.root / 'other.lock'
        for value in (self.lock.read_text().replace(self.sha, 'a'*64),
                      self.lock.read_text().replace(REGISTRY, 'git+https://example.org/test'),
                      self.lock.read_text().replace('shared-lib', '../unexpected')):
            other.write_text(value)
            with self.assertRaises(ValueError):
                inventory([self.lock, other])

    def test_never_extract_config_credentials_or_build_outputs(self):
        for suffix in ('../path', '/absolute', 'config.toml', 'credentials.toml',
                       'git/db/a/hooks/post-checkout', 'registry/src/lib.rs', 'target/debug/lib'):
            with self.subTest(suffix=suffix), self.assertRaises(ValueError):
                selected('cargo-seed/' + suffix, self.crates, True)
