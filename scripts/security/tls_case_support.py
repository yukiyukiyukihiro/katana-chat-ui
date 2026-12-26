#!/usr/bin/env python3
"""コンテナTLS検査の純粋な分類・受入判定を検証する。"""
from __future__ import annotations

import importlib.util
import pathlib
import ssl
import sys

SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))
PROBE_SPEC = importlib.util.spec_from_file_location("check_container_tls", SCRIPT_DIR / "check-container-tls.py")
WRAPPER_SPEC = importlib.util.spec_from_file_location("check_images", SCRIPT_DIR / "check-images.py")
assert PROBE_SPEC is not None and PROBE_SPEC.loader is not None
assert WRAPPER_SPEC is not None and WRAPPER_SPEC.loader is not None
probe = importlib.util.module_from_spec(PROBE_SPEC)
wrapper = importlib.util.module_from_spec(WRAPPER_SPEC)
sys.modules[PROBE_SPEC.name] = probe
sys.modules[WRAPPER_SPEC.name] = wrapper
PROBE_SPEC.loader.exec_module(probe)
WRAPPER_SPEC.loader.exec_module(wrapper)


def passing_hosts() -> dict[str, dict[str, object]]:
    return {
        "control": {"classification": "http_response", "http_status": 200},
        "g3": {"classification": "tls_certificate_verification_error", "verify_code": 20, "verify_message": "unable to get local issuer certificate"},
        "aaa": {"classification": "tls_certificate_verification_error", "verify_code": 20, "verify_message": "unable to get local issuer certificate"},
        "noct": {"classification": "tls_certificate_verification_error", "verify_code": 20, "verify_message": "unable to get local issuer certificate"},
        "aaa_noct": {"classification": "tls_certificate_verification_error", "verify_code": 20, "verify_message": "unable to get local issuer certificate"},
    }


def verification_error(code: int | None, message: str | None) -> ssl.SSLCertVerificationError:
    error = ssl.SSLCertVerificationError(1, message or "certificate verify failed")
    error.verify_code = code
    error.verify_message = message
    return error


def absent_forbidden_matches() -> dict[str, object]:
    return {
        "distrusted_anchor_der_sha256_present": [],
        "impacted_intermediate_spki_sha256_present": [],
        "impacted_intermediate_spki_sha256_absent": sorted(probe.IMPACTED_INTERMEDIATE_SPKI_SHA256),
        "impacted_intermediate_spki_expected_count": 8,
    }
