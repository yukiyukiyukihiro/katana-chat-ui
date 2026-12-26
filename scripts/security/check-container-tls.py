#!/usr/bin/env python3
"""KCU Issue #13 の既定CAストアと5ホストTLS受入を読み取り検査する。"""
from __future__ import annotations
import argparse
import base64
import hashlib
import json
import ssl
import subprocess
import urllib.error
import urllib.request
from pathlib import Path
from tls_policy import (
    FORBIDDEN_TRUST_ANCHOR_DER_SHA256,
    HOSTS,
    IMPACTED_INTERMEDIATES_SOURCE,
    IMPACTED_INTERMEDIATES_SOURCE_SNAPSHOT_SHA256,
    IMPACTED_INTERMEDIATE_SPKI_SHA256,
    aggregate_acceptance,
    classify_error,
    forbidden_inventory_matches,
    host_acceptances,
)


TIMEOUT_SECONDS = 20


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def certificate_public_key(der: bytes, index: int) -> tuple[bytes, str, str]:
    pem = b"-----BEGIN CERTIFICATE-----\n" + base64.b64encode(der) + b"\n-----END CERTIFICATE-----\n"
    output = subprocess.run(
        ["openssl", "x509", "-noout", "-subject", "-issuer", "-pubkey"],
        input=pem, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True,
    ).stdout
    pubkey_start = output.find(b"-----BEGIN PUBLIC KEY-----")
    if pubkey_start < 0:
        raise RuntimeError(f"CA {index} の公開鍵をopensslから取得できません")
    pubkey_der = subprocess.run(
        ["openssl", "pkey", "-pubin", "-outform", "DER"],
        input=output[pubkey_start:], stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True,
    ).stdout
    lines = output[:pubkey_start].decode("utf-8", "replace").splitlines()
    subject = next((line.strip() for line in lines if line.startswith("subject=")), "")
    issuer = next((line.strip() for line in lines if line.startswith("issuer=")), "")
    return pubkey_der, subject, issuer


def cert_inventory(ctx: ssl.SSLContext) -> list[dict[str, str]]:
    result = []
    for index, der in enumerate(ctx.get_ca_certs(binary_form=True)):
        pubkey_der, subject, issuer = certificate_public_key(der, index)
        result.append({
            "subject": subject,
            "issuer": issuer,
            "der_sha256": hashlib.sha256(der).hexdigest(),
            "spki_sha256": hashlib.sha256(pubkey_der).hexdigest(),
        })
    return result


def canonical_inventory_sha256(inventory: list[dict[str, str]]) -> str:
    """標準TLS contextのCA一覧を順序に依存しないJSONとしてhashする。"""
    ordered = sorted(inventory, key=lambda item: (item["der_sha256"], item["spki_sha256"]))
    encoded = json.dumps(ordered, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return hashlib.sha256(encoded).hexdigest()


def native_cafile_sha256(cafile: str | None) -> dict[str, str | None]:
    """Python/OpenSSLが選んだcafileの実バイト列をhashする。"""
    if not cafile:
        return {"status": "UNJUDGED", "path": cafile, "sha256": None, "detail": "default cafile is unavailable"}
    path = Path(cafile)
    try:
        if not path.is_file():
            return {"status": "UNJUDGED", "path": str(path), "sha256": None, "detail": "default cafile is not a regular file"}
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
    except OSError as error:
        return {"status": "UNJUDGED", "path": str(path), "sha256": None, "detail": f"{type(error).__name__}: {error}"}
    return {"status": "PASS", "path": str(path), "sha256": digest, "detail": "raw cafile bytes hashed"}


def peer_certificate(response: object) -> dict[str, str] | None:
    try:
        sock = response.fp.raw._sock
        der = sock.getpeercert(binary_form=True)
    except (AttributeError, OSError):
        return None
    pubkey_der, subject, issuer = certificate_public_key(der, -1)
    return {"subject": subject, "issuer": issuer,
            "der_sha256": hashlib.sha256(der).hexdigest(),
            "spki_sha256": hashlib.sha256(pubkey_der).hexdigest()}


def measure(url: str, opener: urllib.request.OpenerDirector) -> dict[str, object]:
    req = urllib.request.Request(url, headers={"User-Agent": "KCU-Issue13-TLS-Audit/1.0"})
    try:
        with opener.open(req, timeout=TIMEOUT_SECONDS) as response:
            return {"classification": "http_response", "http_status": response.status,
                    "http_reason": response.reason, "peer_certificate": peer_certificate(response)}
    except Exception as error:
        classification, detail, verify_code, verify_message = classify_error(error)
        return {"classification": classification, "detail": detail,
                "verify_code": verify_code, "verify_message": verify_message,
                "http_status": getattr(error, "code", None),
                "peer_certificate": peer_certificate(error) if isinstance(error, urllib.error.HTTPError) else None}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--image-id", required=True)
    args = parser.parse_args()

    ctx = ssl.create_default_context()
    verify = ssl.get_default_verify_paths()
    inventory_status = "PASS"
    inventory_error = None
    try:
        inventory = cert_inventory(ctx)
        inventory_sha256 = canonical_inventory_sha256(inventory)
    except (OSError, RuntimeError, subprocess.CalledProcessError) as error:
        inventory = []
        inventory_sha256 = None
        inventory_status = "UNJUDGED"
        inventory_error = f"{type(error).__name__}: {error}"
    raw_cafile = native_cafile_sha256(verify.cafile)
    forbidden_matches = forbidden_inventory_matches(inventory)

    opener = urllib.request.build_opener(
        urllib.request.ProxyHandler({}), NoRedirect(), urllib.request.HTTPSHandler(context=ctx)
    )
    hosts = {key: measure(url, opener) for key, url in HOSTS.items()}
    acceptances = host_acceptances(hosts)
    for key, result in hosts.items():
        result["acceptance"] = acceptances[key]
    aggregate = aggregate_acceptance(acceptances, forbidden_matches, raw_cafile["status"], inventory_status)
    payload = {
        "image_id": args.image_id,
        "runtime": {"python": __import__("platform").python_version(), "openssl": ssl.OPENSSL_VERSION},
        "tls_verification": "enabled; ssl.create_default_context()",
        "proxy": "disabled; direct requests only",
        "redirects": "disabled; only five configured hosts contacted",
        "timeout_seconds_per_host": TIMEOUT_SECONDS,
        "verify_paths": {key: getattr(verify, key) for key in ("cafile", "capath", "openssl_cafile_env", "openssl_cafile", "openssl_capath_env", "openssl_capath")},
        "native_cafile": raw_cafile,
        "trust_anchor_count": len(inventory),
        "trust_anchor_inventory_status": inventory_status,
        "trust_anchor_inventory_sha256": inventory_sha256,
        "trust_anchor_inventory_error": inventory_error,
        "trust_anchors": inventory,
        "impacted_intermediates_source": IMPACTED_INTERMEDIATES_SOURCE,
        "impacted_intermediates_source_snapshot_sha256": IMPACTED_INTERMEDIATES_SOURCE_SNAPSHOT_SHA256,
        "impacted_intermediates_certificate_count": 16,
        "impacted_intermediates_unique_spki_count": 8,
        "impacted_intermediate_spki_sha256": sorted(IMPACTED_INTERMEDIATE_SPKI_SHA256),
        "forbidden_trust_anchor_matches": forbidden_matches,
        "hosts": hosts,
        "aggregate_acceptance": aggregate,
    }
    args.output.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n")
    summary = {"image_id": args.image_id, "trust_anchor_count": len(inventory),
               "native_cafile": raw_cafile, "trust_anchor_inventory_sha256": inventory_sha256,
               "forbidden_trust_anchor_matches": forbidden_matches, "hosts": hosts,
               "aggregate_acceptance": aggregate}
    print(json.dumps(summary, sort_keys=True))
    return 0 if aggregate == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
