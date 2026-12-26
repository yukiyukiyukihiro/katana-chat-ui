#!/usr/bin/env python3
"""Git hook 用の Issue 参照と依存更新証跡の検査。"""
from __future__ import annotations
import argparse
import re
import sys
from pathlib import Path
from gate_git import (
    GateError,
    changed_paths,
    check_commit_message,
    default_branch,
    git,
    git_environment,
    git_process,
    issue_numbers,
)
from cargo_scopes import (
    _cargo_packages,
    _direct_dependency_names,
    _is_supported_lock,
    _is_supported_manifest,
    _package_changes,
    _scope_for_path,
)
from dependency_contract import _declared_evidence_scopes, _validate_dependency_evidence


def validate_dependency_updates(repo: Path, base: str, target: str, commits: list[str], messages: dict[str, str]) -> bool:
    changes = changed_paths(repo, commits)
    manifest_paths = {path for path in changes if _is_supported_manifest(path)}
    lock_paths = {path for path in changes if _is_supported_lock(path)}
    evidence_paths = {path for path in changes if path.startswith("issues/") and path.endswith("/dependency-update-evidence.json")}
    unsupported = {
        path for path in changes
        if Path(path).name in {"pyproject.toml", "package.json", "poetry.lock", "uv.lock", "pdm.lock", "Pipfile.lock", "package-lock.json", "pnpm-lock.yaml", "yarn.lock"}
    }
    if unsupported:
        raise GateError(f"unsupported dependency manifest/lock changes: {', '.join(sorted(unsupported))}; only Cargo scopes are currently validated")
    if not manifest_paths and not lock_paths:
        if evidence_paths:
            raise GateError("dependency evidence must change in the same range as its Cargo manifest or lockfile")
        return False

    groups: dict[int, set[str]] = {}
    evidence_scope_pairs = {
        evidence_path: _declared_evidence_scopes(repo, target, evidence_path)
        for evidence_path in sorted(evidence_paths)
    }
    for path in sorted(manifest_paths | lock_paths):
        path_issues: set[int] = set()
        for commit in changes[path]:
            path_issues.update(issue_numbers(messages.get(commit, "")))
        if not path_issues:
            raise GateError(f"dependency path {path} is not linked to any positive Issue number in the pushed range")
        expected_scope = _scope_for_path(path, target, repo)
        owners: set[int] = set()
        for evidence_path, declared_scopes in evidence_scope_pairs.items():
            match = re.fullmatch(r"issues/([1-9][0-9]*)/dependency-update-evidence\.json", evidence_path)
            if not match:
                continue
            issue_id = int(match.group(1))
            evidence_commits = changes[evidence_path]
            evidence_references_issue = any(issue_id in issue_numbers(messages.get(commit, "")) for commit in evidence_commits)
            if issue_id in path_issues and evidence_references_issue and expected_scope in declared_scopes:
                owners.add(issue_id)
        if not owners:
            raise GateError(f"dependency path {path} has no uniquely referenced dependency-update-evidence.json owner")
        if len(owners) > 1:
            raise GateError(f"ambiguous dependency evidence owner for {path}: {sorted(owners)}")
        groups.setdefault(next(iter(owners)), set()).add(path)

    expected_evidence_paths = {f"issues/{issue_id}/dependency-update-evidence.json" for issue_id in groups}
    extra_evidence = evidence_paths - expected_evidence_paths
    if extra_evidence:
        raise GateError(f"unpaired dependency evidence files changed: {', '.join(sorted(extra_evidence))}")
    for issue_id, scope_paths in sorted(groups.items()):
        evidence_path = f"issues/{issue_id}/dependency-update-evidence.json"
        evidence_commits = changes.get(evidence_path, set())
        if not evidence_commits or not any(issue_id in issue_numbers(messages.get(commit, "")) for commit in evidence_commits):
            raise GateError(f"dependency changes require {evidence_path} to change in the same pushed commit range")
        _validate_dependency_evidence(repo, base, target, issue_id, evidence_path, scope_paths, changes)
    return True


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    commit_parser = subparsers.add_parser("commit-msg", help="require an Issue reference on non-default branch commits")
    commit_parser.add_argument("message_file", type=Path)
    commit_parser.add_argument("--repo", type=Path, default=Path.cwd())
    args = parser.parse_args(argv)
    try:
        message = args.message_file.read_text(encoding="utf-8", errors="replace")
        check_commit_message(args.repo.resolve(), message)
    except (OSError, GateError) as error:
        print(f"issue gate: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
