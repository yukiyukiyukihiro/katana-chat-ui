#!/usr/bin/env python3
"""Issue #13のLinux/arm64 imageをID固定で検査し、所有containerの終了を確認する。"""
from __future__ import annotations
import hashlib
import json
import re
import signal
import subprocess
import sys
import uuid
from typing import Any
import image_runtime as runtime
from image_runtime import (
    DOCKER_CMD,
    _handle_sigterm,
    cleanup_command,
    command,
    runtime_prefix,
)
from image_provenance import (
    PROBE,
    ROOT,
    _git_environment,
    _source_identity,
    bundle_probe,
    parse_request,
    record_invocation,
)
from image_ownership import (
    EXPECTED_HOSTS,
    OWNER_LABEL,
    RUN_LABEL,
    SHELL,
    container_is_absent,
    owned_container_matches,
    sanitized_image_record,
    save,
    verify_and_cleanup_container,
)


def main() -> int:
    args, output = parse_request(__doc__)
    runtime.SHUTDOWN_SIGNAL = None
    signal.signal(signal.SIGTERM, _handle_sigterm)
    source_identity = _source_identity()
    output.mkdir(parents=True, exist_ok=False)
    bundle = bundle_probe(output, source_identity["source_sha256"])
    owner_token = uuid.uuid4().hex
    run_id = uuid.uuid4().hex
    record_invocation(args, output, source_identity, owner_token, run_id, bundle)
    results: list[dict[str, Any]] = []
    all_pass = True
    for index, image_ref in enumerate(args.images, start=1):
        if runtime.SHUTDOWN_SIGNAL is not None:
            all_pass = False
            break
        slug = re.sub(r"[^A-Za-z0-9_.-]+", "-", image_ref).strip("-.")[:48] or "image"
        item_dir = output / f"{index}-{slug}"
        item_dir.mkdir()
        inspected = cleanup_command(DOCKER_CMD + ["image", "inspect", image_ref], timeout=30)
        item: dict[str, Any] = {"requested_ref": image_ref, "directory": item_dir.name,
                                "inspect_exit": inspected.returncode}
        results.append(item)
        if inspected.returncode != 0:
            save(item_dir / "image-inspect.stderr.log", inspected.stderr)
            save(item_dir / "image-inspect.exit", f"{inspected.returncode}\n")
            item.update({"aggregate_acceptance": "UNJUDGED", "error": "local image inspect failed"})
            all_pass = False
            continue
        try:
            records = json.loads(inspected.stdout)
            if len(records) != 1:
                raise ValueError("inspect did not return exactly one image")
            image = records[0]
        except (json.JSONDecodeError, ValueError) as error:
            save(item_dir / "image-inspect.stderr.log", inspected.stderr)
            save(item_dir / "image-inspect.exit", f"{inspected.returncode}\n")
            item.update({"aggregate_acceptance": "UNJUDGED", "error": f"invalid inspect JSON: {error}"})
            all_pass = False
            continue

        safe_image = sanitized_image_record(image)
        save(item_dir / "image-inspect.json", json.dumps(safe_image, indent=2, sort_keys=True) + "\n")
        save(item_dir / "image-inspect.stderr.log", inspected.stderr)
        save(item_dir / "image-inspect.exit", f"{inspected.returncode}\n")
        image_id = safe_image.get("Id") or ""
        ssl_env = safe_image["ssl_env_override_names"]
        item.update({"image_id": image_id, "os": safe_image.get("Os"),
                     "architecture": safe_image.get("Architecture"),
                     "repo_tags": safe_image.get("RepoTags") or [],
                     "ssl_env_override_names": ssl_env})
        if safe_image.get("Os") != "linux" or safe_image.get("Architecture") != "arm64" or not re.fullmatch(r"sha256:[0-9a-f]{64}", image_id):
            item.update({"aggregate_acceptance": "UNJUDGED", "error": "not a valid immutable linux/arm64 image"})
            all_pass = False
            continue
        if ssl_env:
            item.update({"aggregate_acceptance": "UNJUDGED", "error": "image defines an SSL_CERT_FILE/SSL_CERT_DIR override"})
            all_pass = False
            continue

        cidfile = item_dir / "container.cid"
        if cidfile.exists():
            item.update({"aggregate_acceptance": "UNJUDGED", "error": "fresh CID file already exists"})
            all_pass = False
            continue
        owner_run_label = f"{run_id}-{index}"
        run_argv = DOCKER_CMD + ["run", "--pull=never", "--rm", "--platform", "linux/arm64",
            "--network", "default", "--read-only", "--tmpfs", "/tmp:rw,noexec,nosuid,size=64m",
            "--cap-drop", "ALL", "--security-opt", "no-new-privileges", "--cpus", "1",
            "--label", f"{OWNER_LABEL}={owner_token}", "--label", f"{RUN_LABEL}={owner_run_label}",
            "--cidfile", str(cidfile), "--mount",
            f"type=bind,src={bundle},dst=/check-container-tls.py,readonly",
            "--entrypoint", "/bin/sh", image_id, "-c", SHELL, "kcu-tls-probe", image_id]
        item["docker_run_argv"] = run_argv
        cli_exit = 128 + runtime.SHUTDOWN_SIGNAL if runtime.SHUTDOWN_SIGNAL is not None else 1
        stdout = ""
        stderr = "probe skipped because shutdown was requested" if runtime.SHUTDOWN_SIGNAL is not None else ""
        probe_result: dict[str, Any] = {
            "image_id": image_id,
            "aggregate_acceptance": "UNJUDGED",
            "hosts": {},
            "error": "probe did not produce result.json",
        }
        cleanup: dict[str, Any] = {"owned_container_gone": False, "status": "UNJUDGED"}
        try:
            if runtime.SHUTDOWN_SIGNAL is None:
                try:
                    run = command(run_argv, timeout=180)
                    cli_exit = run.returncode
                    stdout, stderr = run.stdout, run.stderr
                except subprocess.TimeoutExpired as error:
                    cli_exit = 124
                    stdout = error.stdout.decode("utf-8", "replace") if isinstance(error.stdout, bytes) else (error.stdout or "")
                    stderr = error.stderr.decode("utf-8", "replace") if isinstance(error.stderr, bytes) else (error.stderr or "container probe command timed out")
                except KeyboardInterrupt:
                    cli_exit = 130
                    stdout, stderr = "", "container probe interrupted by SIGINT"
            save(item_dir / "container.stdout.json", stdout)
            save(item_dir / "container.stderr.log", stderr)
            save(item_dir / "container.exit", f"{cli_exit}\n")
            item["container_exit"] = cli_exit
            try:
                loaded = json.loads(stdout)
                if not isinstance(loaded, dict):
                    raise ValueError("stdout is not a JSON object")
                probe_result = loaded
            except (json.JSONDecodeError, ValueError) as error:
                probe_result["error"] = f"container did not return probe JSON: {error}"
            item["result"] = probe_result
            save(item_dir / "result.json", json.dumps(probe_result, indent=2, sort_keys=True) + "\n")
        finally:
            try:
                cid = cidfile.read_text(encoding="utf-8").strip() if cidfile.is_file() else None
            except OSError as error:
                cid = None
                item["cid_file_error"] = f"{type(error).__name__}: {error}"
            runtime.CLEANUP_ACTIVE = True
            try:
                cleanup = verify_and_cleanup_container(item_dir, cid, image_id, owner_token, owner_run_label)
            finally:
                runtime.CLEANUP_ACTIVE = False
            item.update(cleanup)

        item["container_exit"] = cli_exit
        item["shutdown_signal"] = runtime.SHUTDOWN_SIGNAL
        hosts = probe_result.get("hosts", {})
        hosts_pass = (isinstance(hosts, dict) and set(hosts) == EXPECTED_HOSTS
                      and all(isinstance(value, dict) and value.get("acceptance") == "PASS" for value in hosts.values()))
        passed = (cli_exit == 0 and probe_result.get("probe_actual_exit") == 0
                  and probe_result.get("image_id") == image_id
                  and probe_result.get("aggregate_acceptance") == "PASS"
                  and hosts_pass and cleanup["owned_container_gone"])
        item["all_five_host_acceptance_pass"] = hosts_pass
        item["wrapper_image_pass"] = passed
        if not passed or runtime.SHUTDOWN_SIGNAL is not None:
            all_pass = False
        if runtime.SHUTDOWN_SIGNAL is not None:
            break

    if runtime.SHUTDOWN_SIGNAL is not None:
        all_pass = False
    receipt = {"schema_version": 3, "probe_sha256": probe_sha,
        "bundle_sha256": hashlib.sha256(bundle.read_bytes()).hexdigest(),
               "source_checkout_identity": source_identity,
               "ssl_environment_overrides": "none", "results": results,
               "shutdown_signal": runtime.SHUTDOWN_SIGNAL,
               "all_images_passed": all_pass}
    payload = json.dumps(receipt, indent=2, sort_keys=True) + "\n"
    save(output / "receipt.json", payload)
    sys.stdout.write(payload)
    return 0 if all_pass and runtime.SHUTDOWN_SIGNAL is None else 1


if __name__ == "__main__":
    raise SystemExit(main())
