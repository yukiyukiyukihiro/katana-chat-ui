#!/usr/bin/env python3
"""docker-cache.pyの単体検査と実Docker安全fixture。"""
from __future__ import annotations
import hashlib
import io
import json
from pathlib import Path
import re
import signal
import sys
import unittest
import uuid
from datetime import datetime, timezone
from typing import Any
from cache_fixture_runtime import (
    CACHE,
    EVIDENCE_PARENT,
    IMAGE_TAG,
    Receipt,
    RecordingDocker,
)
from cache_fixtures import FixtureRegistry
from cache_policy_cases import DockerCacheUnitTests
from cache_integration import DockerCacheIntegrationTests


PENDING_SIGNAL: int | None = None


def _new_evidence_directory() -> tuple[str, Path]:
    run_id = uuid.uuid4().hex[:12]
    directory = EVIDENCE_PARENT / f"run-{datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')}-{run_id}"
    directory.mkdir(parents=True, exist_ok=False)
    return run_id, directory


def _inspect_test_image(docker: CACHE.DockerCli) -> tuple[str, dict[str, Any]]:
    result = docker.run(["image", "inspect", IMAGE_TAG])
    values = json.loads(result.stdout)
    if not isinstance(values, list) or len(values) != 1:
        raise RuntimeError("local fixture image inspect returned an unexpected result")
    image = values[0]
    image_id = image.get("Id")
    if not isinstance(image_id, str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", image_id):
        raise RuntimeError("fixture image did not resolve to a complete immutable image ID")
    if image.get("Os") != "linux" or image.get("Architecture") != "arm64":
        raise RuntimeError(f"fixture image has unexpected platform: {image.get('Os')}/{image.get('Architecture')}")
    return image_id, image


def _signal_handler(signum: int, _frame: Any) -> None:
    global PENDING_SIGNAL
    for handled_signal in (signal.SIGINT, signal.SIGTERM):
        signal.signal(handled_signal, signal.SIG_IGN)
    PENDING_SIGNAL = signum
    # 実行中のDocker CLIをsubprocess.runに回収させてからmain()のfinallyでfixtureを片付ける。
    raise SystemExit(128 + signum)


def main() -> int:
    global PENDING_SIGNAL
    EVIDENCE_PARENT.mkdir(parents=True, exist_ok=True)
    run_id, directory = _new_evidence_directory()
    preflight_docker = RecordingDocker(str(directory / "docker-commands.jsonl"))
    receipt: Receipt | None = Receipt(directory, run_id, None)
    registry: FixtureRegistry | None = None
    exit_code = 1
    output = io.StringIO()
    original_handlers = {sig: signal.signal(sig, _signal_handler) for sig in (signal.SIGINT, signal.SIGTERM)}
    try:
        preflight_docker.run(["info", "--format", "{{.ServerVersion}}|{{.OperatingSystem}}|{{.Containers}}"])
        image_id, image = _inspect_test_image(preflight_docker)
        receipt.set("immutable_image_id_used_for_all_containers", image_id)
        receipt.set(
            "image_inspect",
            {"id": image_id, "os": image.get("Os"), "architecture": image.get("Architecture")},
        )
        registry = FixtureRegistry(run_id, image_id, directory, receipt)
        DockerCacheIntegrationTests.registry = registry
        suite = unittest.TestSuite()
        suite.addTests(unittest.defaultTestLoader.loadTestsFromTestCase(DockerCacheUnitTests))
        suite.addTests(unittest.defaultTestLoader.loadTestsFromTestCase(DockerCacheIntegrationTests))
        result = unittest.TextTestRunner(stream=output, verbosity=2).run(suite)
        exit_code = 0 if result.wasSuccessful() else 1
        receipt.set(
            "test_result",
            {
                "tests_run": result.testsRun,
                "failures": len(result.failures),
                "errors": len(result.errors),
                "was_successful": result.wasSuccessful(),
            },
        )
    except BaseException as error:
        exit_code = error.code if isinstance(error, SystemExit) and isinstance(error.code, int) else 1
        if receipt is not None:
            receipt.set("exception", {"type": type(error).__name__, "message": str(error)})
            if PENDING_SIGNAL is not None:
                receipt.event(
                    "checks",
                    {
                        "name": "termination signal received",
                        "signal": PENDING_SIGNAL,
                        "cleanup_started_after_current_docker_command_returns": True,
                    },
                )
        output.write(f"{type(error).__name__}: {error}\n")
    finally:
        if registry is not None:
            try:
                cleanup_succeeded = registry.cleanup()
            except Exception as error:
                cleanup_succeeded = False
                if receipt is not None:
                    receipt.set("cleanup_exception", {"type": type(error).__name__, "message": str(error)})
            if not cleanup_succeeded:
                exit_code = 1
        if receipt is not None:
            receipt.set("finished_at", datetime.now(timezone.utc).isoformat())
            receipt.set("actual_exit", exit_code)
        DockerCacheIntegrationTests.registry = None
        PENDING_SIGNAL = None
        for sig, handler in original_handlers.items():
            signal.signal(sig, handler)
        report = output.getvalue()
        (directory / "test-output.log").write_text(report, encoding="utf-8")
        if receipt is not None:
            receipt.set("actual_exit", exit_code)
        manifest = []
        for path in sorted(directory.iterdir()):
            if path.is_file() and path.name != "sha256-manifest.txt":
                manifest.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}")
        (directory / "sha256-manifest.txt").write_text("\n".join(manifest) + "\n", encoding="utf-8")
        print(report, end="")
        print(f"docker cache fixture evidence: {directory}")
        print(f"actual_exit={exit_code}")
    return exit_code


if __name__ == "__main__":
    sys.exit(main())
