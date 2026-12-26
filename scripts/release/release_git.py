from __future__ import annotations
import os
import re
import subprocess
from pathlib import Path
from urllib.parse import urlparse


class CleanupError(RuntimeError):
    """cleanup 前提を満たさないか、対象 branch を保持した場合のエラー。"""


NO_UPSTREAM_REMOTE = "__kcu_cleanup_no_upstream__"


def run(args: list[str], repo: Path, *, capture: bool = True) -> subprocess.CompletedProcess[str]:
    env = os.environ.copy()
    for name in tuple(env):
        if name in {
            "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR",
            "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            "GIT_CONFIG", "GIT_CONFIG_COUNT", "GIT_CONFIG_PARAMETERS", "GIT_CEILING_DIRECTORIES",
        } or name.startswith(("GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_")):
            env.pop(name, None)
    try:
        return subprocess.run(
            args,
            cwd=repo,
            check=False,
            stdout=subprocess.PIPE if capture else None,
            stderr=subprocess.PIPE if capture else None,
            text=True,
            env=env,
        )
    except OSError as error:
        raise CleanupError(f"cannot run {' '.join(args)}: {error}") from error


def git(repo: Path, *args: str) -> str:
    result = run(["git", *args], repo)
    if result.returncode != 0:
        detail = (result.stderr or "").strip()
        raise CleanupError(f"git {' '.join(args)} failed: {detail}")
    return result.stdout or ""


def origin_repo(repo: Path) -> str:
    url = git(repo, "config", "--get", "remote.origin.url").strip()
    if not url:
        raise CleanupError("remote.origin.url is not configured")
    if re.match(r"^[^/@:]+@[^/:]+:.+", url):
        host = url.split("@", 1)[1].split(":", 1)[0]
        path = url.split(":", 1)[1]
    else:
        parsed = urlparse(url)
        if parsed.scheme not in {"https", "http", "ssh", "git"} or not parsed.hostname:
            raise CleanupError(f"origin URL is not a GitHub URL: {url!r}")
        host = parsed.hostname
        path = parsed.path.lstrip("/")
    if host.lower() not in {"github.com", "ssh.github.com"}:
        raise CleanupError(f"origin host is not GitHub: {host}")
    path = path.removesuffix(".git").strip("/")
    parts = path.split("/")
    if len(parts) != 2 or not all(parts):
        raise CleanupError(f"origin URL must identify exactly OWNER/REPOSITORY: {url!r}")
    canonical_host = "github.com" if host.lower() == "ssh.github.com" else host.lower()
    return f"{canonical_host}/" + "/".join(parts)


def require_release_published(repo: Path, tag: str) -> None:
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", tag):
        raise CleanupError("--release-tag must be a non-empty tag name without option or path syntax")
    repository = origin_repo(repo)
    result = run(["gh", "release", "view", tag, "--repo", repository, "--json", "isDraft", "--jq", ".isDraft"], repo)
    if result.returncode != 0:
        raise CleanupError(f"GitHub Release {tag} was not found on {repository}, or release lookup failed")
    if (result.stdout or "").strip().lower() != "false":
        raise CleanupError(f"GitHub Release {tag} on {repository} is still a draft or returned an invalid state")


def default_branch(repo: Path) -> str:
    symbolic = run(["git", "symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD"], repo)
    if symbolic.returncode == 0:
        value = (symbolic.stdout or "").strip()
        if value.startswith("origin/") and value.removeprefix("origin/"):
            branch = value.removeprefix("origin/")
            exists = run(["git", "show-ref", "--verify", "--quiet", f"refs/remotes/origin/{branch}"], repo)
            if exists.returncode == 0:
                return branch
            if exists.returncode != 1:
                raise CleanupError(f"cannot inspect origin/{branch}: {(exists.stderr or '').strip()}")
        raise CleanupError(f"origin/HEAD does not identify an existing origin branch: {value!r}")

    if symbolic.returncode != 1:
        raise CleanupError(f"cannot read origin/HEAD: {(symbolic.stderr or '').strip()}")
    candidates = []
    for branch in ("master", "main"):
        exists = run(["git", "show-ref", "--verify", "--quiet", f"refs/remotes/origin/{branch}"], repo)
        if exists.returncode == 0:
            candidates.append(branch)
        elif exists.returncode != 1:
            raise CleanupError(f"cannot inspect origin/{branch}: {(exists.stderr or '').strip()}")
    if len(candidates) == 1:
        return candidates[0]
    if not candidates:
        raise CleanupError("origin/HEAD is unset and neither origin/master nor origin/main exists")
    raise CleanupError("origin/HEAD is unset and both origin/master and origin/main exist; refusing ambiguous default")


def require_clean_worktree(repo: Path) -> None:
    status = git(repo, "status", "--porcelain=v2", "--untracked-files=all")
    if status:
        raise CleanupError("working tree has staged, modified, or untracked files; no branch switch or deletion was attempted")


def used_by_worktree(repo: Path, branch: str) -> bool:
    wanted = f"branch refs/heads/{branch}"
    return wanted in git(repo, "worktree", "list", "--porcelain").splitlines()


def validate_branch_name(repo: Path, branch: str) -> None:
    if not branch or branch.startswith("-"):
        raise CleanupError(f"invalid branch name: {branch!r}")
    result = run(["git", "check-ref-format", f"refs/heads/{branch}"], repo)
    if result.returncode == 1:
        raise CleanupError(f"invalid branch name: {branch!r}")
    if result.returncode != 0:
        raise CleanupError(f"cannot validate branch name {branch!r}: {(result.stderr or '').strip()}")


def local_branch_exists(repo: Path, branch: str) -> bool:
    result = run(["git", "show-ref", "--verify", "--quiet", f"refs/heads/{branch}"], repo)
    if result.returncode not in {0, 1}:
        raise CleanupError(f"cannot inspect local branch {branch}: {(result.stderr or '').strip()}")
    return result.returncode == 0


def remote_tip(repo: Path, branch: str) -> str | None:
    ref = f"refs/heads/{branch}"
    result = run(["git", "ls-remote", "--heads", "origin", ref], repo)
    if result.returncode != 0:
        raise CleanupError(f"cannot read live origin tip for {branch}")
    rows = [row.split() for row in (result.stdout or "").splitlines() if row.strip()]
    matching = [row[0] for row in rows if len(row) == 2 and row[1] == ref]
    if not matching:
        return None
    if len(matching) != 1:
        raise CleanupError(f"origin returned an ambiguous live tip for {branch}")
    return matching[0]
