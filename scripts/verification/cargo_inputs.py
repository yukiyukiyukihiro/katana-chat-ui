"""公開Cargo.lockの和集合。ビルド出力やローカルパッケージは含めない。"""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tomllib
import urllib.request


REGISTRY = 'registry+https://github.com/rust-lang/crates.io-index'
GIT = {
    'https://github.com/lapce/floem',
    'https://github.com/lapce/vger-rs',
    'https://github.com/lapce/winit',
    'https://github.com/jrmoulton/understory',
    'https://github.com/HiroyukiFuruno/KatanA.git',
}


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def inventory(locks):
    crates, commits = {}, set()
    for path in locks:
        for row in tomllib.loads(path.read_text(encoding='utf-8'))['package']:
            source = row.get('source')
            if not source:
                continue
            if source.startswith('git+'):
                url, _, commit = source[4:].partition('?rev=')
                rev, _, resolved = commit.partition('#')
                # revは短縮形でも、取得と検証にはlockの完全なコミットIDだけを使う。
                if (url not in GIT or not re.fullmatch('[a-f0-9]{12,40}', rev)
                        or not re.fullmatch('[a-f0-9]{40}', resolved) or not resolved.startswith(rev)):
                    raise ValueError('only reviewed public Git revisions can be shared')
                commits.add((url, resolved))
                continue
            name, version, checksum = row['name'], row['version'], row['checksum']
            if (source != REGISTRY or not re.fullmatch('[A-Za-z0-9_-]+', name)
                    or not re.fullmatch(r'[0-9][0-9A-Za-z.+_-]*', version)
                    or not re.fullmatch('[0-9a-f]{64}', checksum)):
                raise ValueError('expected a checksummed crates.io package')
            key = f'{name}-{version}.crate'
            if crates.setdefault(key, (name, checksum)) != (name, checksum):
                raise ValueError('conflicting checksums or archive names')
    if not crates:
        raise ValueError('empty dependency set')
    return crates, commits


def cache_id(home):
    registry, = (home / 'registry/cache').glob('index.crates.io-*')
    if not re.fullmatch('index[.]crates[.]io-[a-f0-9]{16}', registry.name):
        raise ValueError('expected the crates.io sparse index')
    return registry.name


def collect(home, seed, crates):
    registry = cache_id(home)
    cache = Path('registry/cache') / registry
    (seed / cache).mkdir(parents=True)

    def copy(key):
        source = home / cache / key
        dest = seed / cache / key
        name, checksum = crates[key]
        if source.exists():
            shutil.copyfile(source, dest)
        else:
            # 履歴fixtureなどマニフェストを持たないlockの分も取得する。
            url = f'https://static.crates.io/crates/{name}/{key}'
            with urllib.request.urlopen(url, timeout=60) as response, dest.open('xb') as stream:
                shutil.copyfileobj(response, stream)
        if sha(dest) != checksum:
            raise ValueError(f'archive checksum mismatch: {key}')

    with ThreadPoolExecutor(max_workers=6) as pool:
        list(pool.map(copy, sorted(crates)))
    index = Path('registry/index') / registry
    config = home / index / 'config.json'
    if json.loads(config.read_bytes()) != dict(dl='https://static.crates.io/crates', api='https://crates.io'):
        raise ValueError('unexpected registry configuration')
    shutil.copytree(home / index / '.cache', seed / index / '.cache')
    shutil.copyfile(config, seed / index / config.name)


def git_source(home, name):
    source, = (p for p in (home / 'git/db').glob(name + '-*')
               if re.fullmatch(re.escape(name) + '-[0-9a-f]{16}', p.name) and not p.is_symlink())
    return source


def git_objects(home, seed, commits):
    # 個人設定・作業ツリー・履歴を転送せず、固定コミットだけを新規DBへ格納する。
    for url, rev in sorted(commits):
        name = url.rsplit('/', 1)[1].removesuffix('.git').lower()
        source = git_source(home, name)
        dest = seed / 'git/db' / source.name
        if not dest.exists():
            subprocess.run(['git', 'init', '--bare', '--template=', dest], check=True)
        subprocess.run(['git', '-C', dest, 'fetch', '--no-tags', '--depth=1', '--no-write-fetch-head',
                        source.resolve().as_uri(), rev + ':refs/heads/seed-' + rev], check=True)
        subprocess.run(['git', '-C', dest, 'cat-file', '-e', rev + '^{commit}'], check=True)
