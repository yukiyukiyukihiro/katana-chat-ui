from __future__ import annotations
import subprocess
import unittest
from cache_fixture_runtime import CACHE, OWNER_LABEL, OWNER_VALUE, RETENTION_LABEL


class DockerCacheUnitTests(unittest.TestCase):
    def test_production_allowlist_is_exact(self) -> None:
        self.assertEqual(
            frozenset({"kcu-v010-linux-target", "kcu-v010-linux-registry"}),
            CACHE.PRODUCTION_POLICY.allowed_names,
        )

    def test_candidate_validation_rejects_unknown_wildcard_and_duplicate(self) -> None:
        policy = CACHE.PRODUCTION_POLICY
        with self.assertRaises(CACHE.CandidateRejected):
            CACHE.validate_candidates(["kcu-v010-linux-target*"], policy)
        with self.assertRaises(CACHE.CandidateRejected):
            CACHE.validate_candidates(["another-project-volume"], policy)
        with self.assertRaises(CACHE.CandidateRejected):
            CACHE.validate_candidates(["kcu-v010-linux-target", "kcu-v010-linux-target"], policy)

    def test_remove_command_failure_keeps_actual_exit_and_error(self) -> None:
        completed = subprocess.CompletedProcess(
            ["docker", "volume", "rm", "kcu-v010-linux-target"],
            17,
            "",
            "volume is in use",
        )
        result = CACHE.remove_result_from_exit("kcu-v010-linux-target", completed)
        self.assertEqual("rm_command_failed", result["status"])
        self.assertEqual(17, result["docker_exit_code"])
        self.assertEqual("volume is in use", result["stderr"])

    def test_empty_owner_policy_does_not_prove_ownership(self) -> None:
        policy = CACHE.VolumePolicy(allowed_names=frozenset({"fixture"}), expected_labels=())
        evidence = CACHE._owner_evidence("fixture", None, policy)
        self.assertFalse(evidence["accepted"])

    def test_evidence_retention_label_overrides_legacy_name(self) -> None:
        labels = {OWNER_LABEL: OWNER_VALUE, RETENTION_LABEL: "evidence"}
        evidence = CACHE._owner_evidence("kcu-v010-linux-target", labels, CACHE.PRODUCTION_POLICY)
        self.assertFalse(evidence["accepted"])
        self.assertEqual("explicit_evidence_retention_label", evidence["basis"])

    def test_non_default_volume_options_fail_closed(self) -> None:
        policy = CACHE.VolumePolicy(
            allowed_names=frozenset({"fixture"}),
            expected_labels=(),
            legacy_unlabeled_names=frozenset({"fixture"}),
        )
        for options in (None, {}):
            with self.subTest(options=options):
                volume = {
                    "Name": "fixture",
                    "Driver": "local",
                    "Scope": "local",
                    "Options": options,
                    "Labels": None,
                }
                record = CACHE._volume_record("fixture", volume, [], policy)
                self.assertTrue(record["eligible_for_removal"])

        volume["Options"] = {"type": "nfs", "o": "addr=192.0.2.10"}
        record = CACHE._volume_record("fixture", volume, [], policy)
        self.assertFalse(record["eligible_for_removal"])
        self.assertIn("volume has non-empty or unsupported mount options", record["reasons"])
