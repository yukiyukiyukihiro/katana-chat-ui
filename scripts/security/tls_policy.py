from __future__ import annotations
import socket
import ssl
import urllib.error
import urllib.request
from typing import Mapping


HOSTS = {
    "control": "https://emudhra.we-have-a-problem.com/",
    "g3": "https://dv-g3b-emudhra.we-have-a-problem.com/",
    "aaa": "https://dv-g3b-aaa-emudhra.we-have-a-problem.com/",
    "noct": "https://dv-g3b-noct-emudhra.we-have-a-problem.com/",
    "aaa_noct": "https://dv-g3b-aaa-noct-emudhra.we-have-a-problem.com/",
}


IMPACTED_INTERMEDIATES_SOURCE = "https://emudhra.we-have-a-problem.com/impacted-intermediates.json"
IMPACTED_INTERMEDIATES_SOURCE_SNAPSHOT_SHA256 = "f67b3abe9b4879f4e91874ed041beccd71257f1db41c588c724ccf12aa90c59e"
IMPACTED_INTERMEDIATE_SPKI_SHA256 = frozenset({
    "43bffa19d6ef651451f6841e019931e96f6f2eaeff28ab4b6f1ce4576de2717b",
    "49dd353dc2b919a3770645117d0e60c16115e7d1bc259eefe734b00ea434fe5f",
    "5c0660a2b164910d8ff589c18e14552e9e0ec237dcefe2cb736d41a4811f81a0",
    "63ecefee431d49523bc1136c4e72d0206a477086caf606cd5cf025686c109cf8",
    "92c063d67e8f14db71d288e11266ffdaf69cbf115f7bab14f3bc2f68d25e0e30",
    "e0254c7fcdc265e2f0f8a428dabb75ab4ae039b4872d62f5ee57f0877d5a8a41",
    "ebed6475c2c2d80fcb199f3fe8dd6e6b3ce60b77eb15d4e42c3dec0c6f5b5105",
    "ec4ffa1ad0ac88081314b7aaffef6a91f97cd57291bb5ba686c5415f5eb4f6b6",
})
FORBIDDEN_TRUST_ANCHOR_DER_SHA256 = frozenset({
    "86a1ecba089c4a8d3bbe2734c612ba341d813e043cf9e8a862cd5c57a36bbe6b",
    "d7a7a0fb5d7e2731d771e9484ebcdef71d5f0c3e0a2948782bc83ee0ea699ef4",
})
OBSERVED_ISSUER_FAILURE_VERIFY_CODES = frozenset({20})


def forbidden_inventory_matches(inventory: list[dict[str, str]]) -> dict[str, object]:
    der_matches = sorted({item["der_sha256"].lower() for item in inventory} & FORBIDDEN_TRUST_ANCHOR_DER_SHA256)
    inventory_spki = {item["spki_sha256"].lower() for item in inventory}
    spki_matches = sorted(inventory_spki & IMPACTED_INTERMEDIATE_SPKI_SHA256)
    return {"distrusted_anchor_der_sha256_present": der_matches,
            "impacted_intermediate_spki_sha256_present": spki_matches,
            "impacted_intermediate_spki_sha256_absent": sorted(IMPACTED_INTERMEDIATE_SPKI_SHA256 - inventory_spki),
            "impacted_intermediate_spki_expected_count": len(IMPACTED_INTERMEDIATE_SPKI_SHA256)}


def _verification_details(error: BaseException) -> tuple[int | None, str | None]:
    code = getattr(error, "verify_code", None)
    message = getattr(error, "verify_message", None)
    return (code if type(code) is int else None, message if isinstance(message, str) else None)


def classify_error(error: BaseException) -> tuple[str, str, int | None, str | None]:
    if isinstance(error, ssl.SSLCertVerificationError):
        code, message = _verification_details(error)
        return "tls_certificate_verification_error", str(error), code, message
    if isinstance(error, urllib.error.HTTPError):
        return "http_response", f"HTTP {error.code} {error.reason}", None, None
    if isinstance(error, urllib.error.URLError):
        reason = error.reason
        if isinstance(reason, ssl.SSLCertVerificationError):
            code, message = _verification_details(reason)
            return "tls_certificate_verification_error", str(reason), code, message
        if isinstance(reason, (socket.timeout, TimeoutError)):
            return "timeout", str(reason), None, None
        if isinstance(reason, socket.gaierror):
            return "dns_error", str(reason), None, None
        if isinstance(reason, OSError):
            return "connection_error", str(reason), None, None
        return "url_error", repr(reason), None, None
    if isinstance(error, (socket.timeout, TimeoutError)):
        return "timeout", str(error), None, None
    if isinstance(error, socket.gaierror):
        return "dns_error", str(error), None, None
    if isinstance(error, OSError):
        return "connection_error", str(error), None, None
    return "unexpected_error", f"{type(error).__name__}: {error}", None, None


def host_acceptances(host_results: Mapping[str, Mapping[str, object]]) -> dict[str, str]:
    """DNS/timeout/接続失敗をTLS証明書拒否として扱わず受入状態を返す。"""
    acceptances = {}
    for key in HOSTS:
        result = host_results.get(key)
        kind = result.get("classification") if isinstance(result, Mapping) else None
        verify_code = result.get("verify_code") if isinstance(result, Mapping) else None
        verify_message = result.get("verify_message") if isinstance(result, Mapping) else None
        trusted_chain_rejection = (
            kind == "tls_certificate_verification_error"
            and type(verify_code) is int
            and verify_code in OBSERVED_ISSUER_FAILURE_VERIFY_CODES
            and isinstance(verify_message, str)
            and bool(verify_message.strip())
        )
        if key == "control":
            status = result.get("http_status") if isinstance(result, Mapping) else None
            if kind == "http_response" and type(status) is int:
                acceptances[key] = "PASS" if 200 <= status < 300 else "FAIL"
            elif kind == "tls_certificate_verification_error":
                acceptances[key] = "FAIL"
            else:
                acceptances[key] = "UNJUDGED"
        else:
            if trusted_chain_rejection:
                acceptances[key] = "PASS"
            elif kind == "http_response":
                acceptances[key] = "FAIL"
            else:
                acceptances[key] = "UNJUDGED"
    return acceptances


def aggregate_acceptance(
    acceptances: Mapping[str, str],
    forbidden_matches: Mapping[str, object],
    raw_cafile_status: str,
    inventory_status: str,
) -> str:
    """TLS受入とCA store完全性を合わせてfail-closedに判定する。"""
    if any(value == "FAIL" for value in acceptances.values()):
        return "FAIL"
    if (forbidden_matches.get("distrusted_anchor_der_sha256_present")
            or forbidden_matches.get("impacted_intermediate_spki_sha256_present")):
        return "FAIL"
    absent_spki = forbidden_matches.get("impacted_intermediate_spki_sha256_absent")
    if (forbidden_matches.get("impacted_intermediate_spki_expected_count") != 8
            or not isinstance(absent_spki, list)
            or any(not isinstance(item, str) for item in absent_spki)
            or set(absent_spki) != IMPACTED_INTERMEDIATE_SPKI_SHA256):
        return "UNJUDGED"
    if set(acceptances) != set(HOSTS) or any(value != "PASS" for value in acceptances.values()):
        return "UNJUDGED"
    if raw_cafile_status != "PASS" or inventory_status != "PASS":
        return "UNJUDGED"
    return "PASS"
