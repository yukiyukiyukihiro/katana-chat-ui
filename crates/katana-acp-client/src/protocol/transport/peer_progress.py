"""子の起動後の経過時間だけを記録する。要求の本文、ID、環境変数は出力しない。"""
import atexit
import sys
import time

_started = time.monotonic_ns()
_progress = open(sys.argv.pop(), "r+", encoding="ascii")


def mark(stage):
    elapsed = (time.monotonic_ns() - _started) // 1_000_000
    print(f"{stage}@{elapsed}", file=_progress, flush=True)


def received(message):
    method = message.get("method")
    if method in ("initialize", "session/new", "session/prompt",
                  "session/set_config_option", "session/cancel", "session/close"):
        mark(method)
    else:
        mark("other")


mark("start")
atexit.register(mark, "exit")
