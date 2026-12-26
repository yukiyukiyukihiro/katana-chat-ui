from __future__ import annotations
import json
import re
import time
from pathlib import Path
from typing import Any
from image_runtime import DOCKER_CMD, cleanup_command


OWNER_LABEL = "com.katana.kcu.issue13.check-owner"
RUN_LABEL = "com.katana.kcu.issue13.check-run"
EXPECTED_HOSTS = {"control", "g3", "aaa", "noct", "aaa_noct"}
CID_PATTERN = re.compile(r"[0-9a-f]{64}")


SHELL = r"""set +e
python3 -B /check-container-tls.py --image-id "$1" --output /tmp/result.json > /tmp/summary.json 2> /tmp/probe.stderr.log
probe_rc=$?
if [ -f /tmp/result.json ]; then
  python3 -B -c 'import json,sys; p=sys.argv[2]; d=json.load(open(p)); d["probe_actual_exit"]=int(sys.argv[1]); open(p,"w").write(json.dumps(d,indent=2,sort_keys=True)+"\n")' "$probe_rc" /tmp/result.json
else
  python3 -B -c 'import json,sys; print(json.dumps({"image_id":sys.argv[2],"aggregate_acceptance":"UNJUDGED","probe_actual_exit":int(sys.argv[1]),"hosts":{},"error":"probe did not produce result.json"},sort_keys=True))' "$probe_rc" "$1" > /tmp/result.json
fi
if [ -f /tmp/summary.json ]; then cat /tmp/summary.json >&2; fi
if [ -f /tmp/probe.stderr.log ]; then cat /tmp/probe.stderr.log >&2; fi
cat /tmp/result.json
exit "$probe_rc"
"""


def save(path: Path, content: str) -> None:
    path.write_text(content, encoding="utf-8")


def container_is_absent(returncode: int, stdout: str, cid: str) -> bool:
    """成功した完全ID照会で空出力の場合だけ消滅と判定する。"""
    if returncode != 0:
        return False
    rows = [line.strip() for line in stdout.splitlines() if line.strip()]
    return not rows and bool(CID_PATTERN.fullmatch(cid))


def sanitized_image_record(image: dict[str, Any]) -> dict[str, Any]:
    """image inspectから必要項目だけを保存し、他の環境変数を落とす。"""
    env = image.get("Config", {}).get("Env") or []
    ssl_names = sorted({item.split("=", 1)[0] for item in env
                        if isinstance(item, str) and item.startswith(("SSL_CERT_FILE=", "SSL_CERT_DIR="))})
    return {
        "Id": image.get("Id"),
        "Os": image.get("Os"),
        "Architecture": image.get("Architecture"),
        "RepoTags": image.get("RepoTags") or [],
        "RootFS": image.get("RootFS"),
        "ssl_env_override_names": ssl_names,
    }


def owned_container_matches(
    inspect_records: Any,
    cid: str,
    image_id: str,
    owner_token: str,
    run_token: str,
) -> tuple[bool, dict[str, Any]]:
    """stop前にCID・immutable image・両owner labelを照合する。"""
    if not isinstance(inspect_records, list) or len(inspect_records) != 1:
        return False, {"inspect_record_count": len(inspect_records) if isinstance(inspect_records, list) else None}
    record = inspect_records[0]
    labels = record.get("Config", {}).get("Labels") or {}
    safe = {
        "Id": record.get("Id"),
        "Image": record.get("Image"),
        "running": (record.get("State") or {}).get("Running"),
        "owner_label_matches": labels.get(OWNER_LABEL) == owner_token,
        "run_label_matches": labels.get(RUN_LABEL) == run_token,
    }
    matches = (record.get("Id") == cid and record.get("Image") == image_id
               and safe["owner_label_matches"] and safe["run_label_matches"])
    return matches, safe


def verify_and_cleanup_container(
    item_dir: Path,
    cid: str | None,
    image_id: str,
    owner_token: str,
    run_token: str,
) -> dict[str, Any]:
    """完全IDで照会し、自分の一致containerだけ通常stopで回収する。"""
    record: dict[str, Any] = {"owned_container_gone": False, "status": "UNJUDGED", "queries": []}
    if not cid or not CID_PATTERN.fullmatch(cid):
        record["detail"] = "CID file is missing or is not a 64-character hexadecimal ID"
        return record
    record["container_id"] = cid
    query_argv = DOCKER_CMD + ["ps", "--all", "--quiet", "--no-trunc", "--filter", f"id={cid}"]
    for attempt in range(1, 11):
        query = cleanup_command(query_argv, timeout=30)
        save(item_dir / f"cleanup-query-{attempt:02d}.stdout.txt", query.stdout)
        save(item_dir / f"cleanup-query-{attempt:02d}.stderr.log", query.stderr)
        save(item_dir / f"cleanup-query-{attempt:02d}.exit", f"{query.returncode}\n")
        query_info = {"attempt": attempt, "exit": query.returncode,
                      "stdout_lines": [line for line in query.stdout.splitlines() if line.strip()]}
        record["queries"].append(query_info)
        if query.returncode != 0:
            record["detail"] = "docker ps exact-ID query failed; absence is unproven"
            return record
        if container_is_absent(query.returncode, query.stdout, cid):
            record.update({"owned_container_gone": True, "status": "PASS", "detail": "exact-ID query succeeded with empty output"})
            return record
        rows = [line.strip() for line in query.stdout.splitlines() if line.strip()]
        if rows != [cid]:
            record["detail"] = "exact-ID query returned an unexpected container ID"
            return record

        inspect = cleanup_command(DOCKER_CMD + ["container", "inspect", cid], timeout=30)
        save(item_dir / f"cleanup-inspect-{attempt:02d}.stderr.log", inspect.stderr)
        save(item_dir / f"cleanup-inspect-{attempt:02d}.exit", f"{inspect.returncode}\n")
        matches = False
        safe_inspect: dict[str, Any] = {}
        if inspect.returncode == 0:
            try:
                matches, safe_inspect = owned_container_matches(
                    json.loads(inspect.stdout), cid, image_id, owner_token, run_token,
                )
            except json.JSONDecodeError:
                safe_inspect = {"error": "container inspect JSON is invalid"}
        record.setdefault("cleanup_checks", []).append({"inspect_exit": inspect.returncode, **safe_inspect})
        if inspect.returncode != 0:
            record["detail"] = "container inspect failed; exact-ID absence will be checked again"
            time.sleep(1)
            continue
        if not matches:
            record["detail"] = "container identity did not match this run; it was not stopped"
            return record
        if not safe_inspect.get("running"):
            record["detail"] = "owned container has stopped; exact-ID absence will be checked again"
            time.sleep(1)
            continue

        stop = cleanup_command(DOCKER_CMD + ["stop", "--time", "10", cid], timeout=30)
        save(item_dir / f"cleanup-stop-{attempt:02d}.stdout.txt", stop.stdout)
        save(item_dir / f"cleanup-stop-{attempt:02d}.stderr.log", stop.stderr)
        save(item_dir / f"cleanup-stop-{attempt:02d}.exit", f"{stop.returncode}\n")
        record.setdefault("stop_results", []).append({"exit": stop.returncode, "force": False})
        if stop.returncode != 0:
            record["detail"] = "normal docker stop failed; exact-ID absence will still be checked"
        time.sleep(1)
    record["detail"] = "owned container did not disappear after bounded exact-ID checks"
    return record
