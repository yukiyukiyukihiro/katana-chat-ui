"""信頼済みの手元のLinux画像検査だけでレジストリのコンパイル結果を共有する。"""
from scripts.coverage.local_registry import archive, cache_options

VOLUME = 'katana-rust-deps-v1-aarch64-0'


def fetch_argv(root, image, paths):
    # 取得処理にはオブジェクト領域も一時targetも渡さない。
    return ['docker', 'run', '--rm', '--init', '--pull', 'never', '--platform', 'linux/arm64',
            '--cpus', '3', '--memory', '2g', '--pids-limit', '256',
            '--mount', f'type=bind,src={root},dst=/workspace,readonly',
            '--mount', 'type=volume,src='+paths['cargo_volume']+',dst=/usr/local/cargo/registry',
            '--workdir', '/workspace', image, 'bash', 'scripts/coverage/native/fetch.sh']


def options(path):
    return ['--pull', 'never', '--network', 'none', *cache_options(path, VOLUME)]
