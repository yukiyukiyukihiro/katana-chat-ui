#!/usr/bin/env bash
set -euo pipefail
cache=/var/cache/katana-rust
[[ $(uname -sm) == 'Linux aarch64' && $CARGO_NET_OFFLINE == true ]]
case $(id -u) in
    0) wrapper=/workspace/scripts/verification/registry-rustc.sh ;;
    10002)
        [[ $# == 2 && $1 == bash && $2 == /tools/scripts/coverage/native/build.sh ]]
        wrapper=/tools/scripts/verification/registry-rustc.sh ;;
    *) exit 1 ;;
esac
[[ -z ${RUSTC_WRAPPER:-} && -z ${RUSTC_WORKSPACE_WRAPPER:-} ]] || exec "$@"
[[ ! -L $cache/.lock && ! -L $cache/objects ]]
exec 9>>"$cache/.lock"
if flock -n -E 75 9; then
    true
else
    code=$?
    [[ $code == 75 ]] || exit "$code"
    echo 'KCU cache busy: direct build'
    exec "$@"
fi
# サーバーとソケットはコンテナ固有。ロック取得済みのプロセスだけが起動する。
tool=$(mktemp -d)
cp /tmp/sccache.tar.gz "$tool/tool.tar.gz"
printf '%s  %s\n' "${KCU_ARCHIVE_SHA:?}" "$tool/tool.tar.gz" | sha256sum -c -
tar -zxf "$tool/tool.tar.gz" --strip-components=1 -C "$tool" sccache-v0.22.0-aarch64-unknown-linux-musl/sccache
export PATH="$tool:$PATH" SCCACHE_SERVER_UDS="$tool/socket" SCCACHE_CONF=/dev/null
# 3ホストの画像検査は外部依存だけで約1.48 GiBを使う。
export SCCACHE_DIR="$cache/objects" SCCACHE_CACHE_SIZE=2048M SCCACHE_IDLE_TIMEOUT=0
# 計測時は cargo-llvm-cov が先にフラグを付け、ここで指定したラッパーへ委譲する。
export RUSTC_WRAPPER="$wrapper"
sccache --start-server
trap 'sccache --stop-server >/dev/null' EXIT
"$@"
sccache --show-stats
du -sk "$SCCACHE_DIR"
