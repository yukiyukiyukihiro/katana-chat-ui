from __future__ import annotations
import json
from cache_fixture_runtime import CACHE, OWNER_LABEL, OWNER_VALUE, TEST_LABEL


def cleanup(registry) -> bool:
    if registry.cleaning or registry.cleanup_complete:
        return registry.cleanup_complete
    registry.cleaning = True
    succeeded = True
    try:
        found_ids = registry.docker.run(
            ["ps", "--all", "--quiet", "--no-trunc", "--filter", f"label={TEST_LABEL}={registry.run_id}"]
        ).stdout.splitlines()
        ids = {item["container_id"] for item in registry.receipt.data["containers"] if item.get("container_id")}
        ids.update(item.strip() for item in found_ids if item.strip())
        for container_id in sorted(ids):
            try:
                inspected = registry.docker.run(["inspect", "--type", "container", container_id])
                container = json.loads(inspected.stdout)[0]
            except Exception as error:  # Preserve uninspectable resources rather than guessing ownership.
                registry.receipt.event(
                    "cleanup",
                    {"resource": "container", "container_id": container_id, "status": "preserved_uninspectable", "error": str(error)},
                )
                succeeded = False
                continue
            exact_name = str(container.get("Name", "")).lstrip("/")
            labels = container.get("Config", {}).get("Labels") or {}
            if (
                exact_name not in registry.container_names
                or not exact_name.startswith(registry.prefix + "-")
                or labels.get(OWNER_LABEL) != OWNER_VALUE
                or labels.get(TEST_LABEL) != registry.run_id
                or container.get("Id") != container_id
            ):
                registry.receipt.event(
                    "cleanup",
                    {"resource": "container", "container_id": container_id, "name": exact_name, "status": "preserved_identity_mismatch"},
                )
                succeeded = False
                continue
            state = container.get("State", {}).get("Status")
            if state == "running":
                stopped = registry.docker.run(["stop", "--timeout", "2", container_id], check=False)
                registry.receipt.event(
                    "cleanup",
                    {"resource": "container", "container_id": container_id, "name": exact_name, "action": "stop", "exit": stopped.returncode},
                )
                if stopped.returncode != 0:
                    current = registry.docker.run(["inspect", "--type", "container", container_id])
                    current_state = json.loads(current.stdout)[0].get("State", {}).get("Status")
                    if current_state == "running":
                        succeeded = False
                        continue
            removed = registry.docker.run(["rm", container_id], check=False)
            all_ids = registry.docker.run(["ps", "--all", "--quiet", "--no-trunc"])
            absence_verified = container_id not in {line.strip() for line in all_ids.stdout.splitlines()}
            registry.receipt.event(
                "cleanup",
                {
                    "resource": "container",
                    "container_id": container_id,
                    "name": exact_name,
                    "action": "rm",
                    "exit": removed.returncode,
                    "absence_verified": absence_verified,
                    "stderr": removed.stderr.strip(),
                },
            )
            if removed.returncode != 0 or not absence_verified:
                succeeded = False

        existing = registry._all_volume_names()
        planned_names = {
            item["name"]
            for item in registry.receipt.data["volumes"]
            if item.get("name", "").startswith(registry.prefix + "-")
        }
        for name in sorted(registry.volume_names | planned_names):
            if name not in existing:
                registry.receipt.event("cleanup", {"resource": "volume", "name": name, "status": "already_absent"})
                continue
            try:
                volume = CACHE._inspect_volume(registry.docker, name)
                labels = volume.get("Labels") or {}
            except Exception as error:
                registry.receipt.event(
                    "cleanup",
                    {"resource": "volume", "name": name, "status": "preserved_uninspectable", "error": str(error)},
                )
                succeeded = False
                continue
            if (
                labels.get(OWNER_LABEL) != OWNER_VALUE
                or labels.get(TEST_LABEL) != registry.run_id
                or not name.startswith(registry.prefix + "-")
            ):
                registry.receipt.event(
                    "cleanup",
                    {"resource": "volume", "name": name, "status": "preserved_identity_mismatch", "labels": labels},
                )
                succeeded = False
                continue
            references = CACHE._container_references(registry.docker, name)
            owned_ids = {
                item["container_id"]
                for item in registry.receipt.data["containers"]
                if item.get("container_id")
            }
            if any(not reference["reference_verified"] or reference["container_id"] not in owned_ids for reference in references):
                registry.receipt.event(
                    "cleanup",
                    {"resource": "volume", "name": name, "status": "preserved_external_reference", "references": references},
                )
                succeeded = False
                continue
            removed = registry.docker.run(["volume", "rm", name], check=False)
            absent = name not in registry._all_volume_names() if removed.returncode == 0 else False
            registry.receipt.event(
                "cleanup",
                {"resource": "volume", "name": name, "action": "volume rm", "exit": removed.returncode, "absence_verified": absent, "stderr": removed.stderr.strip()},
            )
            if removed.returncode != 0 or not absent:
                succeeded = False
    except Exception as error:
        registry.receipt.event("cleanup", {"resource": "registry", "status": "cleanup_error", "error": str(error)})
        succeeded = False
    finally:
        registry.cleaning = False
        registry.cleanup_complete = succeeded
        registry.receipt.set("cleanup_succeeded", succeeded)
    return succeeded
