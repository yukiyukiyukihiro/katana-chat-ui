import glob
import os
import subprocess
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).parent
HELPER = ROOT / "lifecycle.sh"


class LifecycleLogTests(unittest.TestCase):
    def test_mozc_setup_identifies_directory_failure_before_writing(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / ".config").touch()
            result = self.run_helper('HOME=$IME_LIFECYCLE_DIR ime_prepare_mozc', root)
            self.assertEqual(result.returncode, 1)
            self.assertIn("stage=mozc-directory exit=1", (root / "first-anomaly.log").read_text())
            self.assertTrue((root / "mozc-directory.stderr").stat().st_size)
            self.assertNotIn("stage=mozc-write", (root / "events.log").read_text())

    def test_window_manager_requires_a_live_self_reference(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for child, code in [("0x42", 0), ("0x0", 1), ("0x43", 1), ("", 1)]:
                result = self.run_helper(
                    'xprop() { if [[ $1 == -root ]]; then id=0x42; else id=' + child + '; fi; '
                    'echo "_NET_SUPPORTING_WM_CHECK(WINDOW): window id # $id"; }; '
                    'ime_wm_ready "$$"', root)
                self.assertEqual(result.returncode, code, result.stderr)

    def run_helper(self, script: str, directory: Path) -> subprocess.CompletedProcess[str]:
        environment = os.environ.copy()
        environment["IME_LIFECYCLE_DIR"] = str(directory)
        return subprocess.run(
            ["bash", "-c", f"source {HELPER}; ime_lifecycle_init; {script}"],
            env=environment,
            text=True,
            capture_output=True,
            check=False,
        )

    def test_failed_stage_keeps_exit_and_records_first_anomaly_and_stderr(self):
        with tempfile.TemporaryDirectory() as directory:
            result = self.run_helper(
                "ime_lifecycle_run failing-stage bash -c 'echo private-error >&2; exit 23'",
                Path(directory),
            )
            lifecycle = Path(directory)
            self.assertEqual(result.returncode, 23)
            self.assertIn("stage=failing-stage end exit=23", (lifecycle / "events.log").read_text())
            self.assertEqual((lifecycle / "first-anomaly.log").read_text().count("exit=23"), 1)
            self.assertEqual((lifecycle / "failing-stage.stderr").read_text(), "private-error\n")

    def test_first_anomaly_is_not_replaced_by_later_failure(self):
        with tempfile.TemporaryDirectory() as directory:
            result = self.run_helper(
                "ime_lifecycle_run first false || true; ime_lifecycle_run second bash -c 'exit 7'",
                Path(directory),
            )
            self.assertEqual(result.returncode, 7)
            anomaly = (Path(directory) / "first-anomaly.log").read_text()
            self.assertIn("stage=first exit=1", anomaly)
            self.assertNotIn("stage=second", anomaly)

    def test_linux_artifact_selects_failure_logs_without_host_state(self):
        action = ROOT.parents[2] / ".github/actions/verify-native-ime-linux/action.yml"
        upload = action.read_text().split("- uses: actions/upload-artifact@", 1)[1]
        self.assertIn("if: always()", upload.split("with:", 1)[0])
        paths = upload.split("path: |", 1)[1].split("if-no-files-found:", 1)[0]
        prefix = ("${{ github.workspace }}/tmp/verification/copilot-ime-acceptance/"
                  "ime-linux-vello-native22-${{ github.run_id }}/")
        patterns = []
        for path in paths.splitlines():
            if path.strip():
                self.assertTrue(path.strip().startswith(prefix))
                patterns.append(path.strip().removeprefix(prefix))
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            result = self.run_helper("ime_lifecycle_run driver false", root / "ime-lifecycle")
            self.assertEqual(result.returncode, 1)
            (root / "gpui-state").mkdir()
            (root / "gpui-state/session.json").touch()
            selected = {p for pattern in patterns
                        for p in glob.glob(pattern, root_dir=root, recursive=True)}
            self.assertIn("ime-lifecycle/events.log", selected)
            self.assertIn("ime-lifecycle/first-anomaly.log", selected)
            self.assertIn("ime-lifecycle/driver.stderr", selected)
            self.assertNotIn("gpui-state/session.json", selected)


if __name__ == "__main__":
    unittest.main()
