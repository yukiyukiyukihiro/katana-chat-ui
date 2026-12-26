from __future__ import annotations
import hashlib
import json
from pathlib import Path
from urllib.parse import urlparse
from gate_git import GateError, _show, _show_optional
from cargo_scopes import (
    _cargo_packages,
    _direct_dependency_names,
    _package_changes,
    _scope_for_path,
)


def _validate_change_list(value: object, expected: list[dict[str, str]], field: str) -> None:
    if not isinstance(value, list):
        raise GateError(f"dependency evidence {field} must be a list")
    normalized: list[dict[str, str]] = []
    for item in value:
        if not isinstance(item, dict) or not all(isinstance(item.get(key), str) and item[key].strip() for key in ("name", "source", "from", "to")):
            raise GateError(f"dependency evidence {field} entries require non-empty name/source/from/to values")
        normalized.append({key: item[key] for key in ("name", "source", "from", "to")})
    if normalized != expected:
        raise GateError(f"dependency evidence {field} does not match the Cargo.lock diff; expected {expected!r}")


def _validate_dependency_evidence(
    repo: Path,
    base: str,
    target: str,
    issue_id: int,
    evidence_path: str,
    scope_paths: set[str],
    changes: dict[str, set[str]],
) -> None:
    paths_to_scopes: dict[str, tuple[str, str]] = {}
    for path in sorted(scope_paths):
        scope = _scope_for_path(path, target, repo)
        previous = paths_to_scopes.get(scope[0])
        if previous is not None and previous != scope:
            raise GateError(f"ambiguous Cargo dependency scope for {path}")
        paths_to_scopes[scope[0]] = scope

    evidence_bytes = _show(repo, target, evidence_path)
    try:
        evidence = json.loads(evidence_bytes)
    except (UnicodeDecodeError, json.JSONDecodeError) as error:
        raise GateError(f"invalid dependency evidence JSON {evidence_path}: {error}") from error
    if not isinstance(evidence, dict):
        raise GateError("dependency evidence root must be a JSON object")

    upstream = evidence.get("upstream_release")
    upstream_url = upstream.get("url") if isinstance(upstream, dict) else None
    parsed_url = urlparse(upstream_url) if isinstance(upstream_url, str) else None
    upstream_version = upstream.get("version") if isinstance(upstream, dict) else None
    if not isinstance(upstream, dict) or not parsed_url or parsed_url.scheme not in {"https", "http"} or not parsed_url.hostname or not isinstance(upstream_version, str) or not upstream_version.strip() or upstream_version.strip().lower() in {"todo", "tbd", "pending", "unknown", "n/a"} or upstream_version.strip().startswith("<"):
        raise GateError("upstream_release requires a real HTTP(S) url and non-empty version")
    migration = evidence.get("api_migration_note")
    if not isinstance(migration, str) or not migration.strip() or migration.strip().lower() in {"todo", "tbd", "pending", "unknown", "n/a"} or migration.strip().startswith("<"):
        raise GateError("api_migration_note must contain an explicit note (use 'No migration required' when applicable)")
    verification = evidence.get("verification")
    if not isinstance(verification, dict) or verification.get("strict_quality_gate") != "just release-verify":
        raise GateError("verification.strict_quality_gate must name 'just release-verify'")
    commands = verification.get("commands")
    if not isinstance(commands, list) or not commands or any(not isinstance(command, str) or not command.strip() or command.strip().lower() in {"todo", "tbd", "pending"} or command.strip().startswith("<") for command in commands):
        raise GateError("verification.commands must list explicit non-empty verification commands")

    scopes = evidence.get("scopes")
    if not isinstance(scopes, list):
        raise GateError("dependency evidence scopes must be a list")
    evidence_scopes: dict[str, dict[str, object]] = {}
    for entry in scopes:
        if not isinstance(entry, dict) or not isinstance(entry.get("manifest"), str):
            raise GateError("each dependency evidence scope requires a manifest path")
        manifest = entry["manifest"]
        if manifest in evidence_scopes:
            raise GateError(f"duplicate dependency evidence scope: {manifest}")
        evidence_scopes[manifest] = entry
    if set(evidence_scopes) != set(paths_to_scopes):
        raise GateError(f"dependency evidence scopes do not match changed Cargo scopes: expected {sorted(paths_to_scopes)}")

    for manifest, (expected_manifest, lockfile) in paths_to_scopes.items():
        entry = evidence_scopes[manifest]
        if entry.get("lockfile") != lockfile:
            raise GateError(f"dependency evidence maps {manifest} to the wrong lockfile")
        manifest_bytes = _show(repo, target, manifest)
        lock_bytes = _show(repo, target, lockfile)
        if entry.get("manifest_sha256") != hashlib.sha256(manifest_bytes).hexdigest():
            raise GateError(f"manifest_sha256 does not match pushed tree for {manifest}")
        if entry.get("lock_sha256") != hashlib.sha256(lock_bytes).hexdigest():
            raise GateError(f"lock_sha256 does not match pushed tree for {lockfile}")
        changed_scope_files = sorted(path for path in (expected_manifest, lockfile) if path in scope_paths)
        if entry.get("changed_files") != changed_scope_files:
            raise GateError(f"changed_files for {manifest} must equal {changed_scope_files}")

        old_manifest = _show_optional(repo, base, manifest)
        old_lock = _show_optional(repo, base, lockfile)
        direct_names = _direct_dependency_names(old_manifest, manifest) | _direct_dependency_names(manifest_bytes, manifest)
        direct, transitive = _package_changes(
            _cargo_packages(old_lock, lockfile),
            _cargo_packages(lock_bytes, lockfile),
            direct_names,
        )
        if not direct and not transitive and old_manifest == manifest_bytes:
            raise GateError(f"dependency scope {manifest} has neither a package change nor an actual manifest change to document")
        _validate_change_list(entry.get("direct_changes"), direct, "direct_changes")
        _validate_change_list(entry.get("transitive_changes"), transitive, "transitive_changes")


def _declared_evidence_scopes(repo: Path, target: str, evidence_path: str) -> set[tuple[str, str]]:
    evidence_bytes = _show(repo, target, evidence_path)
    try:
        evidence = json.loads(evidence_bytes)
    except (UnicodeDecodeError, json.JSONDecodeError) as error:
        raise GateError(f"invalid dependency evidence JSON {evidence_path}: {error}") from error
    if not isinstance(evidence, dict) or not isinstance(evidence.get("scopes"), list):
        raise GateError(f"dependency evidence {evidence_path} must declare a scopes list")
    scopes: set[tuple[str, str]] = set()
    for entry in evidence["scopes"]:
        if not isinstance(entry, dict) or not isinstance(entry.get("manifest"), str) or not isinstance(entry.get("lockfile"), str):
            raise GateError(f"each dependency evidence scope in {evidence_path} requires manifest and lockfile paths")
        scopes.add((entry["manifest"], entry["lockfile"]))
    return scopes
