"""実際に渡す単一ファイルが外部モジュールなしで起動することを確かめる。"""

import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile

from image_provenance import PROBE, ROOT, bundle_probe


class ProbeBundleTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.expected = {
            str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in (PROBE, PROBE.with_name("tls_policy.py"))
        }

    def test_probe_imports_policy_in_isolation(self):
        archive = bundle_probe(self.root, self.expected)
        with zipfile.ZipFile(archive) as bundle:
            self.assertEqual(set(bundle.namelist()), {"__main__.py", "tls_policy.py"})
        result = subprocess.run(
            [sys.executable, "-I", "-B", str(archive), "--help"],
            cwd=self.root, capture_output=True, text=True, check=True,
        )
        self.assertIn("--image-id", result.stdout)
        self.assertIn("--output", result.stdout)
        second = self.root / "second"
        second.mkdir()
        self.assertEqual(archive.read_bytes(), bundle_probe(second, self.expected).read_bytes())

    def test_changed_source_cannot_be_packaged(self):
        for name in self.expected:
            with self.subTest(path=name):
                directory = self.root / Path(name).stem
                directory.mkdir()
                with self.assertRaisesRegex(RuntimeError, "source changed"):
                    bundle_probe(directory, self.expected | {name: "0" * 64})
                self.assertFalse((directory / "tls-probe.pyz").exists())
