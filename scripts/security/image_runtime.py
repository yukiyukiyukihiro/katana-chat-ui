from __future__ import annotations
import shutil
import subprocess
from pathlib import Path
from typing import Any


ACTIVE_DOCKER_PROCESS: subprocess.Popen[str] | None = None
SHUTDOWN_SIGNAL: int | None = None
CLEANUP_ACTIVE = False


def runtime_prefix(rtk_path: str | None) -> list[str]:
    """RTKがあれば絶対pathとproxyを使い、なければDocker CLIを選ぶ。"""
    if not rtk_path:
        return ["docker"]
    return [str(Path(rtk_path).absolute()), "proxy", "docker"]


DOCKER_CMD = runtime_prefix(shutil.which("rtk"))


def command(argv: list[str], timeout: int | None = None) -> subprocess.CompletedProcess[str]:
    global ACTIVE_DOCKER_PROCESS
    process = subprocess.Popen(argv, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    ACTIVE_DOCKER_PROCESS = process
    try:
        if SHUTDOWN_SIGNAL is not None and not CLEANUP_ACTIVE and process.poll() is None:
            try:
                process.terminate()
            except OSError:
                pass
        try:
            stdout, stderr = process.communicate(timeout=timeout)
        except subprocess.TimeoutExpired as error:
            try:
                process.kill()
            except ProcessLookupError:
                pass
            stdout, stderr = process.communicate()
            raise subprocess.TimeoutExpired(argv, timeout, output=stdout, stderr=stderr) from error
        except KeyboardInterrupt:
            try:
                process.terminate()
            except ProcessLookupError:
                pass
            try:
                process.communicate(timeout=10)
            except subprocess.TimeoutExpired:
                try:
                    process.kill()
                except ProcessLookupError:
                    pass
                process.communicate()
            raise
        return subprocess.CompletedProcess(argv, process.returncode, stdout, stderr)
    finally:
        ACTIVE_DOCKER_PROCESS = None


def _handle_sigterm(signum: int, _frame: Any) -> None:
    """probe中はCLIを止め、呼出し側にCID cleanupとreceipt保存を続けさせる。"""
    global SHUTDOWN_SIGNAL
    SHUTDOWN_SIGNAL = signum
    process = ACTIVE_DOCKER_PROCESS
    if not CLEANUP_ACTIVE and process is not None and process.poll() is None:
        try:
            process.terminate()
        except OSError:
            pass


def cleanup_command(argv: list[str], timeout: int = 30) -> subprocess.CompletedProcess[str]:
    """cleanup中のtimeoutやSIGINTを未判定exitとして記録できる形にする。"""
    try:
        return command(argv, timeout=timeout)
    except subprocess.TimeoutExpired as error:
        stdout = error.stdout.decode("utf-8", "replace") if isinstance(error.stdout, bytes) else (error.stdout or "")
        stderr = error.stderr.decode("utf-8", "replace") if isinstance(error.stderr, bytes) else (error.stderr or "docker cleanup command timed out")
        return subprocess.CompletedProcess(argv, 124, stdout, stderr)
    except KeyboardInterrupt:
        return subprocess.CompletedProcess(argv, 130, "", "docker cleanup command interrupted by SIGINT")
