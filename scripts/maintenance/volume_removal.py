from __future__ import annotations
from datetime import datetime, timezone
import subprocess
from typing import Any, Iterable
from volume_policy import (
    DockerCli,
    VolumePolicy,
    _container_references,
    _inspect_volume,
    _volume_names,
    validate_candidates,
)
from volume_inventory import _volume_options_are_local_default, _volume_record


def remove_result_from_exit(name: str, completed: subprocess.CompletedProcess[str]) -> dict[str, Any]:
    """docker volume rmの実exitとdiagnosticを失わずresultへ写す。"""
    if completed.returncode == 0:
        return {
            "name": name,
            "status": "rm_command_succeeded",
            "docker_exit_code": completed.returncode,
            "stdout": completed.stdout.strip(),
            "stderr": completed.stderr.strip(),
        }
    return {
        "name": name,
        "status": "rm_command_failed",
        "docker_exit_code": completed.returncode,
        "stdout": completed.stdout.strip(),
        "stderr": completed.stderr.strip(),
    }


def remove_volumes(
    names: Iterable[str],
    policy: VolumePolicy,
    docker: DockerCli,
) -> dict[str, Any]:
    candidates = validate_candidates(names, policy)
    results: list[dict[str, Any]] = []
    overall_success = True
    for name in candidates:
        existing = _volume_names(docker)
        if name not in existing:
            results.append({"name": name, "status": "absent", "docker_exit_code": 0})
            continue
        volume = _inspect_volume(docker, name)
        references = _container_references(docker, name)
        record = _volume_record(name, volume, references, policy)
        if (
            volume.get("Driver") != "local"
            or volume.get("Scope") != "local"
            or not record["owner_evidence"]["accepted"]
        ):
            results.append({
                "name": name,
                "status": "refused_owner_or_driver_mismatch",
                "record": record,
                "docker_exit_code": None,
            })
            overall_success = False
            continue
        if references:
            results.append({
                "name": name,
                "status": "refused_container_reference",
                "record": record,
                "docker_exit_code": None,
            })
            overall_success = False
            continue
        if not _volume_options_are_local_default(volume):
            results.append({
                "name": name,
                "status": "refused_unsupported_volume_options",
                "record": record,
                "docker_exit_code": None,
            })
            overall_success = False
            continue

        # 別processの利用開始やvolume置換を検知するため、削除直前にidentityと参照を再取得する。
        latest_names = _volume_names(docker)
        if name not in latest_names:
            results.append({"name": name, "status": "absent_before_rm", "docker_exit_code": 0})
            continue
        latest_volume = _inspect_volume(docker, name)
        latest_references = _container_references(docker, name)
        latest_record = _volume_record(name, latest_volume, latest_references, policy)
        if latest_record["identity"]["fingerprint_sha256"] != record["identity"]["fingerprint_sha256"]:
            results.append({
                "name": name,
                "status": "refused_identity_changed_before_rm",
                "record": latest_record,
                "docker_exit_code": None,
            })
            overall_success = False
            continue
        if latest_references:
            results.append({
                "name": name,
                "status": "refused_container_reference_before_rm",
                "record": latest_record,
                "docker_exit_code": None,
            })
            overall_success = False
            continue
        if (
            not latest_record["owner_evidence"]["accepted"]
            or latest_volume.get("Driver") != "local"
            or latest_volume.get("Scope") != "local"
        ):
            results.append({
                "name": name,
                "status": "refused_owner_or_driver_mismatch_before_rm",
                "record": latest_record,
                "docker_exit_code": None,
            })
            overall_success = False
            continue
        if not _volume_options_are_local_default(latest_volume):
            results.append({
                "name": name,
                "status": "refused_unsupported_volume_options_before_rm",
                "record": latest_record,
                "docker_exit_code": None,
            })
            overall_success = False
            continue

        # 最終確認後の競合はDockerに委ね、forceを使わずdaemonの失敗をそのまま記録する。
        rm = docker.run(["volume", "rm", name], check=False)
        result = remove_result_from_exit(name, rm)
        if rm.returncode != 0:
            results.append(result)
            overall_success = False
            continue
        if name in _volume_names(docker):
            results.append({
                **result,
                "status": "rm_succeeded_but_volume_still_present",
            })
            overall_success = False
            continue
        results.append({**result, "status": "removed_and_absence_verified"})
    return {
        "schema_version": 1,
        "operation": "remove",
        "policy": policy.description,
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "success": overall_success,
        "volumes": results,
    }
