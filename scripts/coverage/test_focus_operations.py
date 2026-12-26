"""専用画面の操作記録の単体試験。OS 入力は行わない。"""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from native.focus import support_probe as probe


class FocusOperationsTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.path = self.root / "operations.jsonl"
        self.enterContext(patch.object(probe, "OUT", self.root))
        self.run_command = self.enterContext(patch.object(probe.subprocess, "run"))
        self.run_command.return_value = subprocess.CompletedProcess([], 0, "ok", "")

    def records(self):
        return [json.loads(line) for line in self.path.read_text().splitlines()]

    def test_screenshots_are_recorded_immediately_without_reopening(self):
        with probe.operation_log():
            with patch.object(Path, "open", side_effect=PermissionError("reopen denied")):
                probe.command(["import", "-window", "12", "preedit.png"])
            self.assertEqual(len(self.records()), 1)
            with patch.object(Path, "open", side_effect=PermissionError("reopen denied")):
                probe.command(["import", "-window", "root", "scene.png"])
        self.assertEqual([r["argv"][-1] for r in self.records()], ["preedit.png", "scene.png"])

    def test_existing_file_prevents_commands_without_overwrite(self):
        self.path.write_text("previous")
        with self.assertRaises(FileExistsError), probe.operation_log():
            probe.command(["ibus", "address"])
        self.assertEqual(self.path.read_text(), "previous")
        self.run_command.assert_not_called()

    def test_unrecorded_input_and_log_replacement_fail(self):
        with self.assertRaisesRegex(RuntimeError, "log required"):
            probe.command(["xdotool", "key", "Return"])
        self.run_command.assert_not_called()
        with self.assertRaisesRegex(RuntimeError, "log replaced"), probe.operation_log():
            probe.command(["ibus", "address"])
            self.path.rename(self.root / "saved")
            self.path.write_text("other")
        self.assertEqual(self.path.read_text(), "other")

    def test_operation_errors_and_timeouts_are_preserved(self):
        argv = ["ibus", "address"]
        self.run_command.side_effect = [
            subprocess.CompletedProcess(argv, 2, "", "error"),
            subprocess.TimeoutExpired(argv, 30),
        ]
        with probe.operation_log():
            with self.assertRaises(subprocess.CalledProcessError):
                probe.command(argv)
            with self.assertRaises(subprocess.TimeoutExpired):
                probe.command(argv)
        error, timeout = self.records()
        self.assertEqual((error["exit"], error["stderr"]), (2, "error"))
        self.assertTrue(timeout["timed_out"])
        for row in (error, timeout):
            self.assertLessEqual(row["started_at"], row["finished_at"])

    def test_write_failure_propagates_and_releases_stream(self):
        with self.assertRaisesRegex(OSError, "write refused"), probe.operation_log():
            with patch.object(probe._operations, "write", side_effect=OSError("write refused")):
                probe.command(["ibus", "address"])
        self.assertIsNone(probe._operations)
