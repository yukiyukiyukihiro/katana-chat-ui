from __future__ import annotations
from datetime import datetime, timezone
import hashlib
import json
from typing import Any
from volume_policy import (
    DockerCacheError,
    DockerCli,
    OWNER_LABEL,
    RETENTION_LABEL,
    VolumePolicy,
    _container_references,
    _inspect_volume,
    _volume_names,
)


def _labels(volume: dict[str, Any]) -> dict[str, str] | None:
    labels = volume.get("Labels")
    if labels is None:
        return None
    if not isinstance(labels, dict) or not all(
        isinstance(key, str) and isinstance(value, str) for key, value in labels.items()
    ):
        raise DockerCacheError(f"volume {volume.get('Name')} has malformed labels")
    return labels


def _owner_evidence(name: str, labels: dict[str, str] | None, policy: VolumePolicy) -> dict[str, Any]:
    normalized = labels or {}
    required = dict(policy.expected_labels)
    labels_match = bool(required) and all(
        normalized.get(key) == value for key, value in required.items()
    )
    preserve_label = normalized.get(RETENTION_LABEL) == "evidence"
    legacy_name_match = name in policy.legacy_unlabeled_names
    legacy_unlabeled = labels is None or labels == {}
    if preserve_label:
        accepted = False
        basis = "explicit_evidence_retention_label"
    elif labels_match:
        accepted = True
        basis = "required_owner_labels"
    elif legacy_name_match and legacy_unlabeled:
        accepted = True
        basis = "exact_legacy_allowlist_name_without_labels"
    else:
        accepted = False
        basis = "owner_not_proven"
    return {
        "expected_labels": required,
        "observed_owner_label": normalized.get(OWNER_LABEL),
        "observed_retention_label": normalized.get(RETENTION_LABEL),
        "exact_allowlist_name_match": name in policy.allowed_names,
        "legacy_unlabeled_exception": legacy_name_match and legacy_unlabeled,
        "accepted": accepted,
        "basis": basis,
    }


def _identity(volume: dict[str, Any]) -> dict[str, Any]:
    attributes = {
        "name": volume.get("Name"),
        "created_at": volume.get("CreatedAt"),
        "driver": volume.get("Driver"),
        "scope": volume.get("Scope"),
        "options": volume.get("Options"),
        "labels": volume.get("Labels"),
    }
    encoded = json.dumps(attributes, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return {
        **attributes,
        "fingerprint_sha256": hashlib.sha256(encoded).hexdigest(),
        "fingerprint_scope": "inspect metadata only; Docker named volumes expose no immutable ID",
    }


def _volume_options_are_local_default(volume: dict[str, Any]) -> bool:
    return volume.get("Options") is None or volume.get("Options") == {}


def _volume_record(
    name: str,
    volume: dict[str, Any],
    references: list[dict[str, Any]],
    policy: VolumePolicy,
) -> dict[str, Any]:
    labels = _labels(volume)
    owner_evidence = _owner_evidence(name, labels, policy)
    reasons: list[str] = []
    if not owner_evidence["accepted"]:
        reasons.append("owner evidence did not match fixed policy")
    if references:
        reasons.append("one or more running, stopped, or unresolved container references exist")
    if volume.get("Driver") != "local":
        reasons.append("volume driver is not local")
    if volume.get("Scope") != "local":
        reasons.append("volume scope is not local")
    if not _volume_options_are_local_default(volume):
        reasons.append("volume has non-empty or unsupported mount options")
    return {
        "name": name,
        "volume_id": volume.get("ID"),
        "volume_id_source": (
            "docker volume inspect ID field" if volume.get("ID") else "not exposed by Docker; see identity fingerprint"
        ),
        "labels": labels,
        "identity": _identity(volume),
        "driver": volume.get("Driver"),
        "scope": volume.get("Scope"),
        "owner_evidence": owner_evidence,
        "container_references": references,
        "eligible_for_removal": not reasons,
        "reasons": reasons,
        "state": "present",
    }


def _absent_record(name: str, policy: VolumePolicy) -> dict[str, Any]:
    return {
        "name": name,
        "volume_id": None,
        "volume_id_source": "volume absent",
        "labels": None,
        "identity": None,
        "driver": None,
        "scope": None,
        "owner_evidence": {
            "expected_labels": dict(policy.expected_labels),
            "observed_owner_label": None,
            "observed_retention_label": None,
            "exact_allowlist_name_match": name in policy.allowed_names,
            "legacy_unlabeled_exception": False,
            "accepted": False,
            "basis": "volume_absent",
        },
        "container_references": [],
        "eligible_for_removal": False,
        "reasons": ["volume does not exist"],
        "state": "absent",
    }


def preview_volumes(policy: VolumePolicy, docker: DockerCli) -> dict[str, Any]:
    names = tuple(sorted(policy.allowed_names))
    existing = _volume_names(docker)
    records = []
    for name in names:
        if name not in existing:
            records.append(_absent_record(name, policy))
            continue
        volume = _inspect_volume(docker, name)
        references = _container_references(docker, name)
        records.append(_volume_record(name, volume, references, policy))
    return {
        "schema_version": 1,
        "operation": "preview",
        "policy": policy.description,
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "volumes": records,
    }
