"""Dockerデーモンを使わず、信頼するCIの単一レイヤーから必要な依存を取り出す。"""
import argparse
import json
from pathlib import Path, PurePosixPath
import re
import shutil
import tarfile
import time

from .cargo_inputs import inventory, sha
from .prepare_image import project


def selected(path, crates, git):
    if '\\' in path or ':' in path or '..' in PurePosixPath(path).parts:
        raise ValueError('invalid layer path')
    path = path.removeprefix('./')
    if not path.startswith('cargo-seed/'):
        raise ValueError('not a dependency layer')
    name = path.removeprefix('cargo-seed/')
    if re.fullmatch('registry/cache/index[.]crates[.]io-[a-f0-9]{16}/[^/]+[.]crate', name):
        return name if Path(name).name in crates else None
    if re.fullmatch(r'registry/index/index[.]crates[.]io-[a-f0-9]{16}/(config[.]json|[.]cache/[\w/-]+)', name):
        return name
    git_path = ('git/db/[a-z0-9-]+/(HEAD|config|shallow|refs/heads/seed-[0-9a-f]+'
                '|objects/[0-9a-f]{2}/[0-9a-f]{38}|objects/pack/pack-[0-9a-f]+[.](idx|pack|rev))')
    if re.fullmatch(git_path, name):
        return name if git else None
    raise ValueError('unrecognized Cargo input')


def unpack(stream, home, crates, git):
    pending = set(crates)
    home.mkdir(parents=True, exist_ok=False)
    with tarfile.open(fileobj=stream, mode='r|*') as layer:
        for member in layer:
            if member.isdir():
                continue
            if not member.isfile():
                raise ValueError('non-regular image member')
            name = selected(member.name, crates, git)
            if not name:
                continue
            dest = home / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            with dest.open('xb') as output:
                shutil.copyfileobj(layer.extractfile(member), output)
            if name.startswith('registry/cache/'):
                if sha(dest) != crates[dest.name][1]:
                    raise ValueError('local Cargo.lock differs')
                pending.remove(dest.name)
    if pending:
        raise ValueError(f'{len(pending)} archives missing from the image')


def install(archive, expected, root, home):
    if sha(archive) != expected:
        raise ValueError('Docker archive digest differs')
    crates, commits = inventory(project(root))
    with tarfile.open(archive) as outer:
        manifest, = json.load(outer.extractfile('manifest.json'))
        layer, = manifest['Layers']
        info = outer.getmember(layer)
        if not info.isfile():
            raise ValueError('invalid Docker layer')
        unpack(outer.extractfile(info), home, crates, commits)
    return len(crates)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('archive', type=Path)
    parser.add_argument('sha256')
    parser.add_argument('project', type=Path)
    parser.add_argument('fresh_cargo_home', type=Path)
    args = parser.parse_args()
    start = time.monotonic()
    count = install(args.archive, args.sha256, args.project.resolve(), args.fresh_cargo_home)
    print(f'{count} crates restored and verified in {time.monotonic()-start:.2f}s')
