"""ローカル検査でだけ使う外部依存キャッシュの信頼境界。"""
import hashlib
import os
from pathlib import Path
import stat


ARCHIVE_SHA = 'cacd62d3ca19167f6ab9a0aeb571bef7b1da368ef008817f3f40074ffa5aceb0'
NATIVE_VOLUME = 'katana-rust-deps-v1-aarch64-10002'
DISABLE = ('CI', 'GITHUB_EVENT_NAME', 'GITHUB_ACTIONS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER')


def archive():
    if os.getenv('KCU_TRUSTED_LOCAL_CACHE') != '1' or any(k in os.environ for k in DISABLE):
        return None
    value = os.getenv('KCU_SCCACHE_ARCHIVE')
    if not value:
        return None
    path = Path(value)
    if (not path.is_absolute() or path.resolve(strict=True) != path or ',' in value
            or not stat.S_ISREG(path.lstat().st_mode)):
        raise ValueError('expected pinned sccache 0.22.0 Linux aarch64 archive')
    with path.open('rb') as stream:
        if hashlib.file_digest(stream, 'sha256').hexdigest() != ARCHIVE_SHA:
            raise ValueError('expected pinned sccache 0.22.0 Linux aarch64 archive')
    return path


def local_archive(paths):
    # 第三者のソースを検査するとき、そのソースから共有領域を参照させない。
    root = str(Path(__file__).resolve().parents[2])
    if paths.get('code_root') != root or paths['workspace'] != root:
        return None
    return archive()


def cache_options(path, volume):
    return ['--env', 'CARGO_NET_OFFLINE=true',
            '--mount', f'type=volume,src={volume},dst=/var/cache/katana-rust',
            '--mount', f'type=bind,src={path},dst=/tmp/sccache.tar.gz,readonly',
            '--env', 'KCU_ARCHIVE_SHA='+ARCHIVE_SHA]
