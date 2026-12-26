from __future__ import annotations
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
from datetime import datetime, timezone
from typing import Any


sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts/maintenance/docker-cache.py"
EVIDENCE_PARENT = ROOT / "tmp/verification/docker-cache-tests"
IMAGE_TAG = "kcu-screenshot-linux-arm64:local"
OWNER_LABEL = "io.katana-chat-ui.cache-owner"
OWNER_VALUE = "katana-chat-ui"
TEST_LABEL = "io.katana-chat-ui.docker-cache-test"
PURPOSE_LABEL = "io.katana-chat-ui.cache-purpose"
RETENTION_LABEL = "io.katana-chat-ui.retention"


def load_cache_module() -> Any:
    spec = importlib.util.spec_from_file_location("kcu_docker_cache", SCRIPT)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {SCRIPT}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


CACHE = load_cache_module()


TEST_SOURCES = (
    "docker-cache.py",
    "volume_policy.py",
    "volume_inventory.py",
    "volume_removal.py",
    "cache_fixture_runtime.py",
    "cache_fixture_cleanup.py",
    "cache_fixtures.py",
    "cache_policy_cases.py",
    "cache_integration.py",
    "test-docker-cache.py",
)


class Receipt:
    def __init__(self, directory: Path, run_id: str, image_id: str | None) -> None:
        self.directory = directory
        self.path = directory / "receipt.json"
        self.data: dict[str, Any] = {
            "schema_version": 1,
            "run_id": run_id,
            "started_at": datetime.now(timezone.utc).isoformat(),
            "source_sha256": {
                path.name: hashlib.sha256(path.read_bytes()).hexdigest()
                for path in (SCRIPT.with_name(name) for name in TEST_SOURCES)
            },
            "image_tag_used_only_for_inspect": IMAGE_TAG,
            "immutable_image_id_used_for_all_containers": image_id,
            "pull_policy": "never",
            "network_policy": "none",
            "volumes": [],
            "containers": [],
            "checks": [],
            "cleanup": [],
            "actual_exit": None,
        }
        self.write()

    def write(self) -> None:
        temporary = self.path.with_suffix(".json.tmp")
        temporary.write_text(json.dumps(self.data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        os.replace(temporary, self.path)

    def event(self, collection: str, value: dict[str, Any]) -> None:
        self.data[collection].append(value)
        self.write()

    def set(self, key: str, value: Any) -> None:
        self.data[key] = value
        self.write()


class RecordingDocker(CACHE.DockerCli):
    """実Docker CLIを実行しながら呼出し結果を記録する。"""

    def __init__(self, command_log: str) -> None:
        self.command_log = command_log
        self.command_records: list[dict[str, Any]] = []

    def run(self, arguments: Any, *, check: bool = True) -> subprocess.CompletedProcess[str]:
        materialized = list(arguments)
        command = ["docker", *materialized]
        started_at = datetime.now(timezone.utc).isoformat()
        try:
            result = super().run(materialized, check=False)
        except CACHE.DockerCacheError as error:
            self._record(
                {
                    "command": command,
                    "started_at": started_at,
                    "finished_at": datetime.now(timezone.utc).isoformat(),
                    "returncode": None,
                    "exception": {"type": type(error).__name__, "message": str(error)},
                }
            )
            raise
        self._record(
            {
                "command": command,
                "started_at": started_at,
                "finished_at": datetime.now(timezone.utc).isoformat(),
                "returncode": result.returncode,
                "stdout_bytes": len(result.stdout.encode("utf-8")),
                "stdout_sha256": hashlib.sha256(result.stdout.encode("utf-8")).hexdigest(),
                "stderr_bytes": len(result.stderr.encode("utf-8")),
                "stderr_sha256": hashlib.sha256(result.stderr.encode("utf-8")).hexdigest(),
            }
        )
        if check and result.returncode != 0:
            detail = result.stderr.strip() or result.stdout.strip() or "no Docker diagnostic"
            raise CACHE.DockerCacheError(
                f"docker {' '.join(materialized)} failed with exit {result.returncode}: {detail}"
            )
        return result

    def _record(self, record: dict[str, Any]) -> None:
        self.command_records.append(
            {"arguments": record["command"][1:], "returncode": record["returncode"]}
        )
        with open(self.command_log, "a", encoding="utf-8") as log:
            log.write(json.dumps(record, ensure_ascii=False) + "\n")
            log.flush()

    def commands_for(self, arguments: list[str]) -> int:
        return sum(1 for record in self.command_records if record["arguments"] == arguments)

    def command_log_records(self) -> list[dict[str, Any]]:
        path = Path(self.command_log or "")
        if not path.exists():
            return []
        return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line]
