#!/usr/bin/env python3
"""コンテナTLS検査の純粋な分類・受入判定を検証する。"""
from __future__ import annotations

import pathlib
import socket
import sys
import unittest
import urllib.error

SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))
from tls_case_support import probe, passing_hosts, verification_error, absent_forbidden_matches
from tls_evidence_cases import WrapperEvidenceTests

class ErrorClassificationTests(unittest.TestCase):
    def test_control_requires_successful_two_hundred_http_response(self) -> None:
        for status, expected in ((200, "PASS"), (204, "PASS"), (302, "FAIL"), (404, "FAIL"), (500, "FAIL")):
            with self.subTest(status=status):
                hosts = passing_hosts()
                hosts["control"] = {"classification": "http_response", "http_status": status}
                self.assertEqual(expected, probe.host_acceptances(hosts)["control"])

    def test_control_without_http_status_is_unjudged(self) -> None:
        hosts = passing_hosts()
        hosts["control"] = {"classification": "http_response"}
        self.assertEqual("UNJUDGED", probe.host_acceptances(hosts)["control"])

    def test_any_http_response_from_rejection_hosts_fails(self) -> None:
        for status in (200, 404, 500):
            with self.subTest(status=status):
                hosts = passing_hosts()
                hosts["g3"] = {"classification": "http_response", "http_status": status}
                self.assertEqual("FAIL", probe.host_acceptances(hosts)["g3"])

    def test_dns_failure_is_not_tls_rejection(self) -> None:
        classification, _, _, _ = probe.classify_error(urllib.error.URLError(socket.gaierror("name lookup failed")))
        self.assertEqual(classification, "dns_error")

    def test_connection_refusal_is_not_tls_rejection(self) -> None:
        classification, _, _, _ = probe.classify_error(urllib.error.URLError(ConnectionRefusedError("refused")))
        self.assertEqual(classification, "connection_error")

    def test_timeout_is_not_tls_rejection(self) -> None:
        classification, _, _, _ = probe.classify_error(urllib.error.URLError(socket.timeout("timed out")))
        self.assertEqual(classification, "timeout")

    def test_certificate_verification_error_is_distinguished(self) -> None:
        error = verification_error(20, "unable to get local issuer certificate")
        classification, detail, verify_code, verify_message = probe.classify_error(error)
        self.assertEqual(classification, "tls_certificate_verification_error")
        self.assertIn("local issuer", detail)
        self.assertEqual(20, verify_code)
        self.assertEqual("unable to get local issuer certificate", verify_message)

    def test_nested_url_error_preserves_chain_verification_code_and_message(self) -> None:
        error = verification_error(21, "unable to verify the first certificate")
        classification, _, verify_code, verify_message = probe.classify_error(urllib.error.URLError(error))
        self.assertEqual("tls_certificate_verification_error", classification)
        self.assertEqual(21, verify_code)
        self.assertEqual("unable to verify the first certificate", verify_message)

    def test_only_observed_local_issuer_failure_code_passes(self) -> None:
        hosts = passing_hosts()
        hosts["g3"] = {
            "classification": "tls_certificate_verification_error",
            "verify_code": 20,
            "verify_message": "unable to get local issuer certificate",
        }
        self.assertEqual("PASS", probe.host_acceptances(hosts)["g3"])

    def test_hostname_expiry_purpose_and_missing_codes_remain_unjudged(self) -> None:
        for code in (2, 10, 18, 19, 21, 23, 26, 27, 28, 62, None):
            with self.subTest(code=code):
                hosts = passing_hosts()
                hosts["g3"] = {
                    "classification": "tls_certificate_verification_error",
                    "verify_code": code,
                    "verify_message": "verification failed",
                }
                self.assertEqual("UNJUDGED", probe.host_acceptances(hosts)["g3"])

    def test_missing_verify_message_does_not_pass_chain_rejection(self) -> None:
        hosts = passing_hosts()
        hosts["g3"] = {"classification": "tls_certificate_verification_error", "verify_code": 20}
        self.assertEqual("UNJUDGED", probe.host_acceptances(hosts)["g3"])

    def test_unrelated_certificate_verification_error_cannot_pass_aggregate(self) -> None:
        hosts = passing_hosts()
        hosts["g3"] = {
            "classification": "tls_certificate_verification_error",
            "verify_code": 62,
            "verify_message": "hostname mismatch",
        }
        status = probe.aggregate_acceptance(
            probe.host_acceptances(hosts), absent_forbidden_matches(), "PASS", "PASS",
        )
        self.assertEqual("UNJUDGED", status)

    def test_non_tls_failures_leave_all_host_acceptance_unjudged(self) -> None:
        for kind in ("dns_error", "connection_error", "timeout"):
            with self.subTest(kind=kind):
                hosts = passing_hosts()
                hosts["g3"] = {"classification": kind}
                self.assertEqual(probe.host_acceptances(hosts)["g3"], "UNJUDGED")


class TrustStoreAcceptanceTests(unittest.TestCase):
    def test_all_eight_impacted_spkis_are_explicitly_checked(self) -> None:
        self.assertEqual(len(probe.IMPACTED_INTERMEDIATE_SPKI_SHA256), 8)
        result = probe.forbidden_inventory_matches([])
        self.assertEqual(result["impacted_intermediate_spki_expected_count"], 8)
        self.assertEqual(result["impacted_intermediate_spki_sha256_absent"], sorted(probe.IMPACTED_INTERMEDIATE_SPKI_SHA256))
        self.assertEqual(probe.IMPACTED_INTERMEDIATES_SOURCE,
                         "https://emudhra.we-have-a-problem.com/impacted-intermediates.json")
        self.assertEqual(probe.IMPACTED_INTERMEDIATES_SOURCE_SNAPSHOT_SHA256,
                         "f67b3abe9b4879f4e91874ed041beccd71257f1db41c588c724ccf12aa90c59e")

    def test_canonical_inventory_hash_is_order_independent(self) -> None:
        first = [
            {"der_sha256": "b", "spki_sha256": "2"},
            {"der_sha256": "a", "spki_sha256": "1"},
        ]
        self.assertEqual(probe.canonical_inventory_sha256(first),
                         probe.canonical_inventory_sha256(list(reversed(first))))

    def test_unavailable_native_cafile_hash_is_unjudged_without_a_digest(self) -> None:
        result = probe.native_cafile_sha256(None)
        self.assertEqual(result["status"], "UNJUDGED")
        self.assertIsNone(result["sha256"])

    def test_either_forbidden_anchor_fails_even_when_every_host_passes(self) -> None:
        for fingerprint in sorted(probe.FORBIDDEN_TRUST_ANCHOR_DER_SHA256):
            with self.subTest(fingerprint=fingerprint):
                match = {
                    "distrusted_anchor_der_sha256_present": [fingerprint],
                    "impacted_intermediate_spki_sha256_present": [],
                    "impacted_intermediate_spki_sha256_absent": sorted(probe.IMPACTED_INTERMEDIATE_SPKI_SHA256),
                    "impacted_intermediate_spki_expected_count": 8,
                }
                status = probe.aggregate_acceptance(probe.host_acceptances(passing_hosts()), match, "PASS", "PASS")
                self.assertEqual(status, "FAIL")

    def test_impacted_intermediate_spki_fails_even_when_every_host_passes(self) -> None:
        match = absent_forbidden_matches()
        match["impacted_intermediate_spki_sha256_present"] = [sorted(probe.IMPACTED_INTERMEDIATE_SPKI_SHA256)[0]]
        status = probe.aggregate_acceptance(probe.host_acceptances(passing_hosts()), match, "PASS", "PASS")
        self.assertEqual(status, "FAIL")

    def test_missing_bundle_hash_is_unjudged_even_when_every_host_passes(self) -> None:
        status = probe.aggregate_acceptance(probe.host_acceptances(passing_hosts()), absent_forbidden_matches(), "UNJUDGED", "PASS")
        self.assertEqual(status, "UNJUDGED")

    def test_any_dns_or_connection_failure_keeps_aggregate_unjudged(self) -> None:
        for kind in ("dns_error", "connection_error", "timeout"):
            with self.subTest(kind=kind):
                hosts = passing_hosts()
                hosts["aaa"] = {"classification": kind}
                status = probe.aggregate_acceptance(probe.host_acceptances(hosts), absent_forbidden_matches(), "PASS", "PASS")
                self.assertEqual(status, "UNJUDGED")


if __name__ == "__main__":
    unittest.main()
