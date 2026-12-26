from __future__ import annotations
import json
from pathlib import Path
import re
import subprocess
from typing import Any
from cache_fixture_runtime import (
    CACHE,
    OWNER_LABEL,
    OWNER_VALUE,
    PURPOSE_LABEL,
    RETENTION_LABEL,
    Receipt,
    RecordingDocker,
    TEST_LABEL,
)
from cache_fixture_cleanup import cleanup
from volume_inventory import _identity


class FixtureRegistryBase:
    """このtestが作成したrun token付きcontainerとvolumeだけを管理する。"""

    def __init__(self, run_id: str, image_id: str, directory: Path, receipt: Receipt) -> None:
        self.run_id = run_id
        self.prefix = f"kcu-issue14-test-{run_id}"
        self.image_id = image_id
        self.directory = directory
        self.receipt = receipt
        self.docker = CACHE.DockerCli()
        self.volume_labels = {
            OWNER_LABEL: OWNER_VALUE,
            TEST_LABEL: run_id,
        }
        self.container_labels = {OWNER_LABEL: OWNER_VALUE, TEST_LABEL: run_id}
        self.volume_names: set[str] = set()
        self.container_names: set[str] = set()
        self.volume_names_for_test: set[str] = set()
        self.cleaning = False
        self.cleanup_complete = False

    def _all_volume_names(self) -> set[str]:
        return CACHE._volume_names(self.docker)

    def _assert_volume_name_free(self, name: str) -> None:
        if name in self._all_volume_names():
            raise RuntimeError(f"fixture volume name collision; leaving it untouched: {name}")

    def _assert_container_name_free(self, name: str) -> None:
        result = self.docker.run(
            ["ps", "--all", "--quiet", "--no-trunc", "--filter", f"name=/{name}"]
        )
        for container_id in result.stdout.splitlines():
            if not container_id.strip():
                continue
            inspected = self.docker.run(["inspect", "--type", "container", container_id.strip()])
            data = json.loads(inspected.stdout)[0]
            if str(data.get("Name", "")).lstrip("/") == name:
                raise RuntimeError(f"fixture container name collision; leaving it untouched: {name}")

    def create_volume(self, suffix: str, *, purpose: str, retention: str | None = None) -> str:
        name = f"{self.prefix}-{suffix}"
        self._assert_volume_name_free(name)
        labels = {**self.volume_labels, PURPOSE_LABEL: purpose}
        if retention is not None:
            labels[RETENTION_LABEL] = retention
        generation = 1 + sum(1 for item in self.receipt.data["volumes"] if item["name"] == name)
        self.receipt.event("volumes", {
            "name": name,
            "generation": generation,
            "labels": labels,
            "state": "planned",
            "volume_id": None,
        })
        arguments = ["volume", "create"]
        for key, value in labels.items():
            arguments.extend(["--label", f"{key}={value}"])
        arguments.append(name)
        self.docker.run(arguments)
        volume = CACHE._inspect_volume(self.docker, name)
        observed_labels = volume.get("Labels") or {}
        if observed_labels != labels:
            self.receipt.event(
                "checks",
                {
                    "name": "fixture volume ownership confirmed",
                    "volume": name,
                    "passed": False,
                    "observed_labels": observed_labels,
                },
            )
            raise RuntimeError(f"fixture volume ownership did not match; preserving {name}")
        self.volume_names.add(name)
        entry = next(
            item for item in reversed(self.receipt.data["volumes"])
            if item["name"] == name and item["generation"] == generation
        )
        entry.update({
            "state": "created",
            "volume_id": volume.get("ID"),
            "identity": _identity(volume),
        })
        self.receipt.write()
        return name

    def create_container(
        self,
        suffix: str,
        volume_name: str,
        command: list[str],
    ) -> str:
        name = f"{self.prefix}-{suffix}"
        self._assert_container_name_free(name)
        self.container_names.add(name)
        self.receipt.event(
            "containers",
            {
                "name": name,
                "volume_name": volume_name,
                "state": "planned",
                "container_id": None,
                "image_id": self.image_id,
                "pull_policy": "never",
                "network": "none",
                "labels": self.container_labels,
            },
        )
        arguments = [
            "create",
            "--pull=never",
            "--platform=linux/arm64",
            "--network=none",
            "--name",
            name,
        ]
        for key, value in self.container_labels.items():
            arguments.extend(["--label", f"{key}={value}"])
        arguments.extend([
            "--mount",
            f"type=volume,src={volume_name},dst=/fixture",
            self.image_id,
            *command,
        ])
        result = self.docker.run(arguments)
        container_id = result.stdout.strip()
        if not re.fullmatch(r"[0-9a-f]{64}", container_id):
            raise RuntimeError(f"Docker did not return a complete container ID for {name}")
        inspected = self.docker.run(["inspect", "--type", "container", container_id])
        container = json.loads(inspected.stdout)[0]
        if (
            container.get("Id") != container_id
            or str(container.get("Name", "")).lstrip("/") != name
            or container.get("Config", {}).get("Labels", {}).get(OWNER_LABEL) != OWNER_VALUE
            or container.get("Config", {}).get("Labels", {}).get(TEST_LABEL) != self.run_id
            or not any(
                mount.get("Type") == "volume" and mount.get("Name") == volume_name
                for mount in container.get("Mounts", [])
            )
        ):
            raise RuntimeError(f"fixture container ownership/mount did not match for {name}")
        entry = next(item for item in self.receipt.data["containers"] if item["name"] == name)
        entry.update({"state": "created", "container_id": container_id})
        self.receipt.write()
        return container_id

    def start(self, container_id: str, *, attach: bool = False) -> subprocess.CompletedProcess[str]:
        arguments = ["start"]
        if attach:
            arguments.append("--attach")
        arguments.append(container_id)
        return self.docker.run(arguments)

    def stop(self, container_id: str) -> None:
        self.docker.run(["stop", "--timeout", "2", container_id])

    def record_check(self, name: str, passed: bool, **details: Any) -> None:
        self.receipt.event("checks", {"name": name, "passed": passed, **details})

    def cleanup(self) -> bool:
        return cleanup(self)


class FixtureRegistry(FixtureRegistryBase):
    def __init__(self, run_id: str, image_id: str, directory: Path, receipt: Receipt) -> None:
        super().__init__(run_id, image_id, directory, receipt)
        self.docker = RecordingDocker(str(directory / "docker-commands.jsonl"))

    def commands_for(self, arguments: list[str]) -> int:
        assert isinstance(self.docker, RecordingDocker)
        return self.docker.commands_for(arguments)

    def command_log_records(self) -> list[dict[str, Any]]:
        assert isinstance(self.docker, RecordingDocker)
        return self.docker.command_log_records()
