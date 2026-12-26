from __future__ import annotations
from dataclasses import dataclass
import json
import subprocess
from typing import Any, Iterable


OWNER_LABEL = "io.katana-chat-ui.cache-owner"
OWNER_VALUE = "katana-chat-ui"
RETENTION_LABEL = "io.katana-chat-ui.retention"
LEGACY_VOLUME_NAMES = (
    "kcu-v010-linux-target",
    "kcu-v010-linux-registry",
)
LEGACY_ALLOWLIST = frozenset(LEGACY_VOLUME_NAMES)


class DockerCacheError(RuntimeError):
    """Docker照会に失敗し、所有者や使用状態を確認できない。"""


class CandidateRejected(ValueError):
    """要求されたvolume名が指定policyの完全一致allowlistにない。"""


@dataclass(frozen=True)
class VolumePolicy:
    """CLI固定allowlistと隔離Docker fixtureの内部allowlist。"""

    allowed_names: frozenset[str]
    expected_labels: tuple[tuple[str, str], ...]
    legacy_unlabeled_names: frozenset[str] = frozenset()
    description: str = ""


PRODUCTION_POLICY = VolumePolicy(
    allowed_names=LEGACY_ALLOWLIST,
    expected_labels=((OWNER_LABEL, OWNER_VALUE), (RETENTION_LABEL, "cache")),
    legacy_unlabeled_names=LEGACY_ALLOWLIST,
    description="KCU fixed-name legacy cache allowlist",
)


class DockerCli:
    """shellを介さずDocker CLIを実行する。"""

    def run(self, arguments: Iterable[str], *, check: bool = True) -> subprocess.CompletedProcess[str]:
        command = ["docker", *arguments]
        try:
            result = subprocess.run(command, capture_output=True, text=True, check=False)
        except OSError as error:
            raise DockerCacheError(f"could not execute Docker CLI: {error}") from error
        if check and result.returncode != 0:
            detail = result.stderr.strip() or result.stdout.strip() or "no Docker diagnostic"
            raise DockerCacheError(
                f"docker {' '.join(arguments)} failed with exit {result.returncode}: {detail}"
            )
        return result


def validate_candidates(names: Iterable[str], policy: VolumePolicy) -> tuple[str, ...]:
    candidates = tuple(names)
    if not candidates:
        raise CandidateRejected("at least one exact volume name is required")
    if len(set(candidates)) != len(candidates):
        raise CandidateRejected("duplicate volume names are not accepted")
    for name in candidates:
        if not name or any(character in name for character in "*?[]/\\"):
            raise CandidateRejected(f"invalid exact volume name: {name!r}")
        if name not in policy.allowed_names:
            raise CandidateRejected(f"volume is not in the fixed allowlist: {name}")
    return candidates


def _volume_names(docker: DockerCli) -> set[str]:
    result = docker.run(["volume", "ls", "--quiet"])
    return {line.strip() for line in result.stdout.splitlines() if line.strip()}


def _inspect_volume(docker: DockerCli, name: str) -> dict[str, Any]:
    result = docker.run(["volume", "inspect", name])
    try:
        data = json.loads(result.stdout)
    except json.JSONDecodeError as error:
        raise DockerCacheError(f"docker volume inspect returned invalid JSON for {name}") from error
    if not isinstance(data, list) or len(data) != 1 or not isinstance(data[0], dict):
        raise DockerCacheError(f"docker volume inspect returned an unexpected result for {name}")
    if data[0].get("Name") != name:
        raise DockerCacheError(f"docker volume inspect identity did not match requested name {name}")
    return data[0]


def _container_references(docker: DockerCli, volume_name: str) -> list[dict[str, Any]]:
    listed = docker.run(
        ["ps", "--all", "--quiet", "--no-trunc", "--filter", f"volume={volume_name}"]
    )
    references: list[dict[str, Any]] = []
    for container_id in (line.strip() for line in listed.stdout.splitlines()):
        if not container_id:
            continue
        inspected = docker.run(["inspect", "--type", "container", container_id])
        try:
            containers = json.loads(inspected.stdout)
        except json.JSONDecodeError as error:
            raise DockerCacheError(f"docker inspect returned invalid JSON for container {container_id}") from error
        if not isinstance(containers, list) or len(containers) != 1 or not isinstance(containers[0], dict):
            raise DockerCacheError(f"docker inspect returned an unexpected container result for {container_id}")
        container = containers[0]
        matches = [
            mount
            for mount in container.get("Mounts", [])
            if mount.get("Type") == "volume" and mount.get("Name") == volume_name
        ]
        if not matches:
            # filterとinspectの結果が食い違う場合は、参照なしと断定せず削除を止める。
            references.append(
                {
                    "container_id": container.get("Id", container_id),
                    "name": str(container.get("Name", "")).lstrip("/"),
                    "state": container.get("State", {}).get("Status", "unknown"),
                    "mount_destination": None,
                    "read_write": None,
                    "reference_verified": False,
                }
            )
            continue
        for mount in matches:
            references.append(
                {
                    "container_id": container.get("Id", container_id),
                    "name": str(container.get("Name", "")).lstrip("/"),
                    "state": container.get("State", {}).get("Status", "unknown"),
                    "mount_destination": mount.get("Destination"),
                    "read_write": mount.get("RW"),
                    "reference_verified": True,
                }
            )
    return references
