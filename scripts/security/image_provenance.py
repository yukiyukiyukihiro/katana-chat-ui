from __future__ import annotations
import argparse
import hashlib
import os
import subprocess
from pathlib import Path
from typing import Any
import zipfile
import json
from image_runtime import DOCKER_CMD
from image_ownership import save


ROOT = Path(__file__).resolve().parents[2]
PROBE = ROOT / "scripts/security/check-container-tls.py"


SOURCE_FILES = (
    PROBE,
    PROBE.with_name("tls_policy.py"),
    PROBE.with_name("check-images.py"),
    PROBE.with_name("image_runtime.py"),
    PROBE.with_name("image_ownership.py"),
    Path(__file__).resolve(),
    ROOT / "scripts/screenshot/linux/Dockerfile",
    ROOT / "scripts/manual-ui/ime/Dockerfile",
)


def _git_environment(environ: dict[str, str] | None = None) -> dict[str, str]:
    source = os.environ if environ is None else environ
    sanitized = {key: value for key, value in source.items() if not key.startswith("GIT_")}
    sanitized["GIT_OPTIONAL_LOCKS"] = "0"
    sanitized["LC_ALL"] = "C"
    return sanitized


def _source_identity() -> dict[str, Any]:
    env = _git_environment()

    def git_output(*arguments: str) -> str:
        result = subprocess.run(
            ["git", "-C", str(ROOT), *arguments],
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
            env=env,
        )
        if result.returncode != 0:
            raise RuntimeError(f"git {arguments[0]} failed with exit {result.returncode}")
        return result.stdout

    head = git_output("rev-parse", "HEAD").strip()
    status = git_output("status", "--porcelain=v1", "--untracked-files=all", "--no-renames")
    hashes: dict[str, str] = {}
    for path in SOURCE_FILES:
        if not path.is_file():
            raise RuntimeError(f"source identity file is missing: {path}")
        hashes[str(path.relative_to(ROOT))] = hashlib.sha256(path.read_bytes()).hexdigest()
    return {
        "scope": "inspection checkout at invocation time; does not prove which source built an image",
        "source_head": head,
        "source_dirty": bool(status),
        "changed_entry_count": sum(1 for line in status.splitlines() if line),
        "status_sha256": hashlib.sha256(status.encode("utf-8")).hexdigest(),
        "source_sha256": hashes,
    }


def bundle_probe(output: Path, expected: dict[str, str]) -> Path:
    # 検査環境に渡すのは照合済みの二つのソースを含む単一の読み取り専用ファイルだけ。
    archive = output / "tls-probe.pyz"
    sources = {}
    for path, entry in [(PROBE, "__main__.py"), (PROBE.with_name("tls_policy.py"), "tls_policy.py")]:
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != expected[str(path.relative_to(ROOT))]:
            raise RuntimeError(f"source changed while assembling probe: {path.name}")
        sources[entry] = data
    with zipfile.ZipFile(archive, "x") as target:
        for entry, data in sources.items():
            target.writestr(zipfile.ZipInfo(entry), data)
    return archive


def parse_request(description: str):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--output-dir", required=True, type=Path,
                        help="fresh output directory under repository tmp/")
    parser.add_argument("images", nargs="+", help="one or two local image tags or IDs")
    args = parser.parse_args()
    if not 1 <= len(args.images) <= 2:
        parser.error("pass one or two images")
    output = args.output_dir.expanduser().resolve()
    try:
        output.relative_to((ROOT / "tmp").resolve())
    except ValueError:
        parser.error("--output-dir must be under repository tmp/")
    if output.exists():
        parser.error("--output-dir must be fresh and must not already exist")
    if not PROBE.is_file():
        parser.error(f"probe file is missing: {PROBE}")
    return args, output


def record_invocation(args, output, source_identity, owner_token, run_id, bundle) -> dict[str, Any]:
    identity = {
        "probe_sha256": source_identity["source_sha256"][str(PROBE.relative_to(ROOT))],
        "bundle_sha256": hashlib.sha256(bundle.read_bytes()).hexdigest(),
        "source_checkout_identity": source_identity,
        "ssl_environment_overrides": "none",
    }
    save(output / "invocation.json", json.dumps({
        **identity,
        "image_refs": args.images,
        "probe_path": str(PROBE),
        "docker_cli_prefix": DOCKER_CMD,
        "container_policy": ["--pull=never", "--platform linux/arm64", "--network default",
                             "--read-only", "--tmpfs /tmp", "--cap-drop ALL",
                             "--entrypoint /bin/sh", "--rm", "one read-only probe-file mount"],
        "owner_token_sha256": hashlib.sha256(owner_token.encode()).hexdigest(),
        "run_id": run_id,
    }, indent=2) + "\n")
    return identity
