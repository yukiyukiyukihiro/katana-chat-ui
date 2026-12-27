"""Actions専用。公開済みの依存を一時領域で取得しデータ用Dockerイメージを作る。"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

from .cargo_inputs import collect, git_objects, inventory, sha

PROJECTS = ('KatanA', 'katana-ast-lint', 'katana-document-viewer', 'katana-language-editor',
            'katana-markdown-linter', 'katana-markdown-model', 'katana-render-runtime',
            'katana-resvg', 'katana-ui-core')
ROOT = Path(__file__).resolve().parents[2]


def project(root):
    output = subprocess.check_output(['git', 'ls-files', '-z', '--', 'Cargo.lock',
                                      ':(glob)**/Cargo.lock'], cwd=root)
    locks = [root / path.decode() for path in output.split(b'\0') if path]
    if not locks or any(p.is_symlink() or not p.resolve().is_relative_to(root) for p in locks):
        raise ValueError('missing or external Cargo.lock')
    return locks


def manifests(root, locks):
    for lock in locks:
        manifest = lock.with_suffix('.toml')
        # vendorは元のワークスペースから切り離され、履歴fixtureにはlockしかない。
        if manifest.is_file() and lock.relative_to(root).parts[0] != 'vendor':
            yield manifest


def fetch(manifest, home, scratch, offline=False):
    env = dict(PATH=os.environ['PATH'], HOME=str(scratch), CARGO_HOME=str(home),
               RUSTUP_HOME=os.environ.get('RUSTUP_HOME', str(Path.home() / '.rustup')),
               RUSTUP_TOOLCHAIN='1.100.1', GIT_TERMINAL_PROMPT='0')
    subprocess.run(['cargo', 'fetch', '--locked', '--manifest-path', manifest,
                    *(['--offline'] if offline else [])], check=True, cwd=scratch, env=env)


def prepare(scratch, seed):
    home = scratch / 'cargo'
    hashes, commits_by_repo, locks, builds = {}, {}, [], []
    for name in ('katana-chat-ui', *PROJECTS):
        root = ROOT if name == 'katana-chat-ui' else scratch / name
        if root != ROOT:
            url = f'https://github.com/yukiyukiyukihiro/{name}.git'
            subprocess.run(['git', 'clone', '--depth=1', '--no-tags', url, root], check=True)
        paths = project(root)
        commits_by_repo[name] = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip()
        print(f'{name} {commits_by_repo[name]} ({len(paths)} locks)', flush=True)
        inventory(paths)
        hashes[name] = {str(p.relative_to(root)): sha(p) for p in paths}
        locks.extend(paths)
        builds.extend(manifests(root, paths))
    crates, commits = inventory(locks)
    for manifest in builds:
        fetch(manifest, home, scratch)
    collect(home, seed, crates)
    git_objects(home, seed, commits)
    report = dict(locks=hashes, projects=commits_by_repo, archives=len(crates), git_revisions=sorted(commits),
                  manifests=len(builds), bytes=sum(p.stat().st_size for p in seed.rglob('*') if p.is_file()))
    check = scratch / 'check'
    # 展開済みソースを二重に保持しない。新しいCargo homeで配布対象だけを検査する。
    shutil.rmtree(home)
    shutil.copytree(seed, check)
    for manifest in builds:
        fetch(manifest, check, scratch, offline=True)
    return report


def main():
    if os.getenv('GITHUB_ACTIONS') != 'true' or os.getenv('RUNNER_OS') != 'Linux':
        raise SystemExit('image creation is restricted to Linux Actions runners')
    started = time.monotonic()
    dest = Path(os.environ['RUNNER_TEMP']).resolve() / 'distribution'
    dest.mkdir()
    with tempfile.TemporaryDirectory(dir=dest.parent) as temp:
        scratch = Path(temp)
        seed = scratch / 'data'
        report = prepare(scratch, seed)
        archive = dest / 'cargo-inputs.tar'
        if shutil.disk_usage(dest).free < 3 * report['bytes']:
            raise RuntimeError('insufficient space for the image and export')
        subprocess.run(['docker', 'buildx', 'build', '-t', 'katana-cargo-inputs:' + os.environ['GITHUB_SHA'],
                        '--output', f'type=docker,dest={archive}', '-f', '-', seed],
                       input=b'FROM scratch\nCOPY . /cargo-seed/\n', check=True)
    report.update(archive_bytes=archive.stat().st_size, sha256=sha(archive),
                  seconds=round(time.monotonic() - started, 2))
    (dest / 'inventory.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
