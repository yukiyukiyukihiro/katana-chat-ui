from __future__ import annotations
import os
import re
import subprocess
from pathlib import Path
from typing import Iterable


class GateError(RuntimeError):
    """リポジトリ変更が hook の契約を満たさない場合のエラー。"""


ISSUE_PATTERN = re.compile(r"(?<![\w./-])(?:issue[\s_/#-]*|#)(\d+)\b", re.IGNORECASE)


def git(repo: Path, *args: str, text: bool = True) -> str | bytes:
    result = git_process(repo, *args, text=text)
    if result.returncode != 0:
        detail = result.stderr.strip() if isinstance(result.stderr, str) else result.stderr.decode(errors="replace").strip()
        raise GateError(f"git {' '.join(args)} failed: {detail}")
    return result.stdout


def git_environment() -> dict[str, str]:
    env = os.environ.copy()
    for name in tuple(env):
        if name in {
            "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR",
            "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            "GIT_CONFIG", "GIT_CONFIG_COUNT", "GIT_CONFIG_PARAMETERS", "GIT_CEILING_DIRECTORIES",
        } or name.startswith(("GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_")):
            env.pop(name, None)
    return env


def git_process(repo: Path, *args: str, text: bool = True) -> subprocess.CompletedProcess[str] | subprocess.CompletedProcess[bytes]:
    try:
        return subprocess.run(
            ["git", "-C", str(repo), *args],
            check=False,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=text,
            env=git_environment(),
        )
    except OSError as error:
        raise GateError(f"cannot run git {' '.join(args)}: {error}") from error


def issue_numbers(message: str) -> set[int]:
    return {number for match in ISSUE_PATTERN.findall(message) if (number := int(match)) > 0}


def default_branch(repo: Path) -> str:
    symbolic = git_process(repo, "symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD")
    if symbolic.returncode == 0:
        value = symbolic.stdout.strip()
        if value.startswith("origin/") and value.removeprefix("origin/"):
            branch = value.removeprefix("origin/")
            exists = git_process(repo, "show-ref", "--verify", "--quiet", f"refs/remotes/origin/{branch}")
            if exists.returncode == 0:
                return branch
            if exists.returncode != 1:
                raise GateError(f"cannot inspect origin/{branch}: {exists.stderr.strip()}")
        raise GateError(f"origin/HEAD does not identify an existing origin branch: {value!r}")

    if symbolic.returncode != 1:
        raise GateError(f"cannot read origin/HEAD: {symbolic.stderr.strip()}")
    candidates = []
    for name in ("master", "main"):
        exists = git_process(repo, "show-ref", "--verify", "--quiet", f"refs/remotes/origin/{name}")
        if exists.returncode == 0:
            candidates.append(name)
        elif exists.returncode != 1:
            raise GateError(f"cannot inspect origin/{name}: {exists.stderr.strip()}")
    if len(candidates) == 1:
        return candidates[0]
    if not candidates:
        raise GateError("origin/HEAD is unset and neither origin/master nor origin/main exists")
    raise GateError("origin/HEAD is unset and both origin/master and origin/main exist; default is ambiguous")


def check_commit_message(repo: Path, message: str) -> None:
    branch = str(git(repo, "rev-parse", "--abbrev-ref", "HEAD")).strip()
    default = default_branch(repo)
    if branch == default:
        return
    if not issue_numbers(message):
        raise GateError(f"new commit on non-default branch {branch!r} must include a positive Issue reference")


def _show(repo: Path, revision: str, path: str) -> bytes:
    if not re.fullmatch(r"[0-9a-fA-F]{40,64}", revision):
        raise GateError(f"invalid commit object id: {revision!r}")
    result = git_process(repo, "show", f"{revision}:{path}", text=False)
    if result.returncode != 0:
        detail = result.stderr.decode("utf-8", errors="replace") if isinstance(result.stderr, bytes) else result.stderr
        if "does not exist in" in detail or "exists on disk, but not in" in detail:
            raise GateError(f"{path} does not exist at {revision}")
        raise GateError(f"cannot inspect {path} at {revision}: {detail.strip()}")
    return result.stdout


def _show_optional(repo: Path, revision: str, path: str) -> bytes:
    if not re.fullmatch(r"[0-9a-fA-F]{40,64}", revision):
        raise GateError(f"invalid commit object id: {revision!r}")
    result = git_process(repo, "show", f"{revision}:{path}", text=False)
    if result.returncode == 0:
        return result.stdout
    detail = result.stderr.decode("utf-8", errors="replace") if isinstance(result.stderr, bytes) else result.stderr
    if "does not exist in" in detail or "exists on disk, but not in" in detail:
        return b""
    raise GateError(f"cannot inspect optional path {path} at {revision}: {detail.strip()}")


def _name_status(repo: Path, commit: str) -> list[tuple[str, str]]:
    parents = str(git(repo, "rev-list", "--parents", "-n", "1", commit)).split()
    if not parents:
        raise GateError(f"cannot resolve commit {commit}")
    if len(parents) > 1:
        diff_range = [parents[1], commit]
        root_option: list[str] = []
    else:
        diff_range = [commit]
        root_option = ["--root"]
    result = git_process(repo, "diff-tree", *root_option, "--no-renames", "--no-commit-id", "--name-status", "-r", "-z", *diff_range, text=False)
    if result.returncode != 0:
        raise GateError(f"cannot inspect changed paths for {commit}")
    tokens = result.stdout.decode("utf-8", errors="surrogateescape").split("\0")
    tokens = [token for token in tokens if token]
    changes: list[tuple[str, str]] = []
    index = 0
    while index < len(tokens):
        status = tokens[index]
        index += 1
        if index >= len(tokens):
            raise GateError(f"malformed git diff-tree output for {commit}")
        path = tokens[index]
        index += 1
        changes.append((status, path))
    return changes


def changed_paths(repo: Path, commits: Iterable[str]) -> dict[str, set[str]]:
    changed: dict[str, set[str]] = {}
    for commit in commits:
        for status, path in _name_status(repo, commit):
            changed.setdefault(path, set()).add(commit)
    return changed
