from __future__ import annotations
import subprocess
import sys
import unittest
from cache_fixture_runtime import (
    CACHE,
    OWNER_LABEL,
    OWNER_VALUE,
    PURPOSE_LABEL,
    ROOT,
    SCRIPT,
    TEST_LABEL,
)
from cache_fixtures import FixtureRegistry


class DockerCacheIntegrationTests(unittest.TestCase):
    registry: FixtureRegistry | None = None

    def test_real_docker_cache_volume_contract(self) -> None:
        if self.registry is None:
            self.fail("fixture registry was not initialized")
        registry = self.registry
        eligible = registry.create_volume("unreferenced", purpose="target-cache")
        running_volume = registry.create_volume("running-reference", purpose="target-cache")
        stopped_volume = registry.create_volume("stopped-reference", purpose="target-cache")
        late_volume = registry.create_volume("late-reference", purpose="target-cache")
        wrong_purpose = registry.create_volume("wrong-purpose", purpose="verification-record", retention="evidence")
        unrelated = registry.create_volume("unrelated", purpose="unrelated-cache")
        evidence = registry.create_volume("evidence", purpose="verification-record", retention="evidence")
        registry.volume_names_for_test = {
            eligible,
            running_volume,
            stopped_volume,
            late_volume,
            wrong_purpose,
        }
        policy = CACHE.VolumePolicy(
            allowed_names=frozenset(registry.volume_names_for_test),
            expected_labels=(
                (OWNER_LABEL, OWNER_VALUE),
                (TEST_LABEL, registry.run_id),
                (PURPOSE_LABEL, "target-cache"),
            ),
            description=f"test-only explicit fixture policy {registry.run_id}",
        )

        running_id = registry.create_container(
            "holder-running",
            running_volume,
            ["/bin/bash", "-lc", "trap 'exit 0' TERM; while :; do sleep 5 & wait $!; done"],
        )
        registry.start(running_id)
        stopped_id = registry.create_container(
            "holder-stopped",
            stopped_volume,
            ["/bin/bash", "-lc", "trap 'exit 0' TERM; while :; do sleep 5 & wait $!; done"],
        )
        registry.start(stopped_id)
        registry.stop(stopped_id)

        first_preview = CACHE.preview_volumes(policy, registry.docker)
        registry.receipt.set("preview_before_attach", first_preview)
        by_name = {item["name"]: item for item in first_preview["volumes"]}
        self.assertEqual("present", by_name[eligible]["state"])
        self.assertTrue(by_name[eligible]["eligible_for_removal"])
        self.assertEqual([], by_name[eligible]["container_references"])
        self.assertEqual("running", by_name[running_volume]["container_references"][0]["state"])
        self.assertEqual("exited", by_name[stopped_volume]["container_references"][0]["state"])
        self.assertFalse(by_name[wrong_purpose]["owner_evidence"]["accepted"])
        self.assertIsNone(by_name[eligible]["volume_id"])
        self.assertEqual(64, len(by_name[eligible]["identity"]["fingerprint_sha256"]))
        self.assertNotIn(unrelated, by_name)
        self.assertNotIn(evidence, by_name)
        registry.record_check(
            "initial preview separates eligible, referenced and unowned candidates",
            True,
            eligible=eligible,
            running_reference=running_volume,
            stopped_reference=stopped_volume,
            excluded_unrelated=unrelated,
            excluded_evidence=evidence,
        )

        running_calls_before = registry.docker.commands_for(["volume", "rm", running_volume])
        stopped_calls_before = registry.docker.commands_for(["volume", "rm", stopped_volume])
        blocked = CACHE.remove_volumes([running_volume, stopped_volume, wrong_purpose], policy, registry.docker)
        registry.receipt.set("remove_referenced_and_wrong_owner_result", blocked)
        statuses = {item["name"]: item["status"] for item in blocked["volumes"]}
        self.assertFalse(blocked["success"])
        self.assertEqual("refused_container_reference", statuses[running_volume])
        self.assertEqual("refused_container_reference", statuses[stopped_volume])
        self.assertEqual("refused_owner_or_driver_mismatch", statuses[wrong_purpose])
        self.assertEqual(running_calls_before, registry.docker.commands_for(["volume", "rm", running_volume]))
        self.assertEqual(stopped_calls_before, registry.docker.commands_for(["volume", "rm", stopped_volume]))

        # preview後に参照を追加し、toolの再確認とdaemon自身のin-use拒否を別々に確認する。
        late_before = CACHE.preview_volumes(policy, registry.docker)
        late_record = next(item for item in late_before["volumes"] if item["name"] == late_volume)
        self.assertTrue(late_record["eligible_for_removal"])
        late_id = registry.create_container(
            "holder-late-stopped",
            late_volume,
            ["/bin/bash", "-lc", "trap 'exit 0' TERM; while :; do sleep 5 & wait $!; done"],
        )
        registry.start(late_id)
        registry.stop(late_id)
        daemon_rm = registry.docker.run(["volume", "rm", late_volume], check=False)
        registry.receipt.set(
            "daemon_in_use_rejection_after_unreferenced_scan",
            {
                "scanned_unreferenced": True,
                "attached_container_id": late_id,
                "docker_volume_rm_exit": daemon_rm.returncode,
                "stdout": daemon_rm.stdout.strip(),
                "stderr": daemon_rm.stderr.strip(),
                "force_used": False,
            },
        )
        self.assertNotEqual(0, daemon_rm.returncode)
        self.assertIn("in use", (daemon_rm.stdout + daemon_rm.stderr).lower())
        self.assertIn(late_volume, CACHE._volume_names(registry.docker))
        late_rm_calls_before = registry.docker.commands_for(["volume", "rm", late_volume])
        late_blocked = CACHE.remove_volumes([late_volume], policy, registry.docker)
        self.assertFalse(late_blocked["success"])
        self.assertEqual("refused_container_reference", late_blocked["volumes"][0]["status"])
        self.assertEqual(late_rm_calls_before, registry.docker.commands_for(["volume", "rm", late_volume]))

        removed = CACHE.remove_volumes([eligible], policy, registry.docker)
        registry.receipt.set("remove_unreferenced_result", removed)
        self.assertTrue(removed["success"])
        self.assertEqual("removed_and_absence_verified", removed["volumes"][0]["status"])
        after_delete = CACHE.preview_volumes(policy, registry.docker)
        absent = next(item for item in after_delete["volumes"] if item["name"] == eligible)
        self.assertEqual("absent", absent["state"])
        repeated_remove = CACHE.remove_volumes([eligible], policy, registry.docker)
        self.assertTrue(repeated_remove["success"])
        self.assertEqual("absent", repeated_remove["volumes"][0]["status"])

        # 削除済みfixtureを再作成し、新containerから生成したartifactが保持されることを確認する。
        recreated = registry.create_volume("unreferenced", purpose="target-cache")
        self.assertEqual(eligible, recreated)
        writer_id = registry.create_container(
            "regenerate-writer",
            recreated,
            ["/bin/bash", "-lc", "printf '%s\\n' 'cache-regenerated' > /fixture/cache-proof.txt"],
        )
        writer = registry.start(writer_id, attach=True)
        self.assertEqual(0, writer.returncode, writer.stderr)
        reader_id = registry.create_container(
            "regenerate-reader",
            recreated,
            ["/bin/bash", "-lc", "test \"$(cat /fixture/cache-proof.txt)\" = cache-regenerated"],
        )
        reader = registry.start(reader_id, attach=True)
        self.assertEqual(0, reader.returncode, reader.stderr)
        registry.record_check(
            "deleted fixture volume recreated and retained a regenerated artifact",
            True,
            volume_name=recreated,
            writer_container_id=writer_id,
            reader_container_id=reader_id,
            artifact="/fixture/cache-proof.txt",
        )

        names_after = CACHE._volume_names(registry.docker)
        for kept in (running_volume, stopped_volume, late_volume, wrong_purpose, unrelated, evidence):
            self.assertIn(kept, names_after)
        registry.record_check(
            "all referenced, wrong-purpose, unrelated and evidence fixtures remain",
            True,
            retained=[running_volume, stopped_volume, late_volume, wrong_purpose, unrelated, evidence],
        )

        before_unknown_cli = len(registry.docker.command_log_records())
        invalid_cli = subprocess.run(
            [sys.executable, str(SCRIPT), "--remove", "kcu-v010-linux-target*"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        registry.receipt.set(
            "production_cli_unknown_name_rejection",
            {"exit": invalid_cli.returncode, "stdout": invalid_cli.stdout.strip(), "stderr": invalid_cli.stderr.strip()},
        )
        self.assertEqual(2, invalid_cli.returncode)
        self.assertEqual(before_unknown_cli, len(registry.docker.command_log_records()))
