"""CI scope must not admit a partial aggregate."""
import json
import os
from pathlib import Path
import subprocess
import sys
import textwrap
import unittest

import ci_predecessors
from ci_predecessors import predecessors
from common import InvalidEvidence


class PredecessorTests(unittest.TestCase):
    def setUp(self):
        names = ("lint", "ast-lint", "test", "ui-harness", "native-ui-matrix",
                 "mac-workspace-all-features", "native")
        self.required = {name: {"result": "success", "outputs": {}} for name in names}
        self.scope = {"result": "success", "outputs": {"scope": "full"}}

    def check(self, **updates):
        return predecessors(json.dumps({**self.required, "validation-scope": self.scope, **updates}).encode())

    def test_complete_run_retains_all_outputs(self):
        self.required["native"]["outputs"]["artifact_id"] = "123"
        self.assertEqual(self.check(), self.required)

    def test_skipped_or_failed_checks_are_rejected(self):
        for name in (*self.required, "validation-scope"):
            for result in ("skipped", "failure", "cancelled"):
                with self.subTest(name=name, result=result), self.assertRaises(InvalidEvidence):
                    self.check(**{name: {"result": result}})

    def test_documentation_cannot_issue_coverage_evidence(self):
        for scope in ("documentation", "", "unknown"):
            self.scope["outputs"]["scope"] = scope
            with self.assertRaises(InvalidEvidence):
                self.check()

    def test_exact_job_set_is_required(self):
        with self.assertRaises(InvalidEvidence):
            self.check(extra={"result": "success"})
        del self.required["test"]
        with self.assertRaises(InvalidEvidence):
            self.check()

    def test_producers_avoid_work_only_when_an_independent_result_is_final(self):
        for name in ("lint", "ast-lint", "test", "ui-harness", "native-ui-matrix"):
            for state in ("failure", "cancelled", "skipped", "timed_out", "startup_failure"):
                with self.subTest(name=name, state=state), self.assertRaises(InvalidEvidence):
                    ci_predecessors.check_parallel([dict(name=name, status="completed", conclusion=state)])
        ci_predecessors.check_parallel([
            dict(name="test", status="completed", conclusion="success"),
            dict(name="native-ui-matrix", status="in_progress", conclusion=None),
            dict(name="unrelated", status="completed", conclusion="failure"),
        ])


class ScheduleTests(unittest.TestCase):
    def setUp(self):
        root = Path(__file__).resolve().parents[2]
        workflow = (root / ".github/workflows/ci.yml").read_text()
        self.workflow = workflow
        self.subject = (root / ".github/actions/coverage-source-checkout/action.yml").read_text()
        self.job = workflow.split("\n  coverage:\n", 1)[1].split("\n  ui-harness:", 1)[0]
        self.names = ["validation-scope", "mac-workspace-all-features", "native", "lint",
                      "ast-lint", "test", "ui-harness", "native-ui-matrix"]

    def test_required_aggregate_cannot_be_skipped_or_hide_a_failure(self):
        self.assertIn("if: always() && github.event.pull_request.draft != true", self.job)
        self.assertIn("needs: [" + ", ".join(self.names) + "]", self.job)
        self.assertIn("runs-on: ubuntu-24.04-arm", self.job)
        self.assertNotIn("macos-", self.job)
        self.assertNotIn("continue-on-error", self.job)
        self.assertIn("env: *prerequisites", self.job)
        self.assertIn("needs: [validation-scope, mac-workspace-all-features]", self.workflow)
        self.assertIn("ref: ${{ github.workflow_sha }}", self.workflow.split("&source-checkout", 1)[1])
        steps = ["*scope-check", "Check full job results", "*source-checkout",
                 "scripts/coverage/ci_predecessors.py", "coverage-source-checkout",
                 "coverage-toolchain", "Official common coverage", "Publish coverage aggregate bundle"]
        positions = [self.job.index(step) for step in steps]
        self.assertEqual(positions, sorted(positions))

    def test_linux_aggregate_uses_the_measured_checkout_for_mac_source_paths(self):
        self.assertIn("if: github.job == 'coverage' && runner.os == 'Linux'", self.subject)
        self.assertIn("destination=/Users/runner/work/katana-chat-ui/katana-chat-ui/.coverage-source",
                      [line.strip() for line in self.subject.splitlines()])
        self.assertIn('cd "$GITHUB_WORKSPACE/.coverage-source"', self.subject)
        self.assertIn('git ls-files -z | rsync -a --from0 --files-from=- ./ "$destination/"', self.subject)

    def test_actual_before_checkout_step_rejects_incomplete_results(self):
        block = self.job.split("- name: Check full job results\n", 1)[1].split("\n      - ", 1)[0]
        self.assertIn("if: needs.validation-scope.outputs.scope == 'full'", block)
        self.assertIn("NEEDS_JSON: ${{ toJSON(needs) }}", block)
        self.assertIn("shell: python3 -I {0}", block)
        program = textwrap.dedent(block.split("run: |\n", 1)[1])

        def run(jobs):
            result = subprocess.run([sys.executable, "-I", "-c", program], capture_output=True,
                                    env=dict(os.environ, NEEDS_JSON=json.dumps(jobs)))
            if result.returncode:
                self.assertEqual(result.stderr.strip(), b"Incomplete CI prerequisites")
            return result.returncode

        full = {name: {"result": "success"} for name in self.names}
        self.assertEqual(run(full), 0)
        for name in self.names:
            for state in ("failure", "cancelled", "skipped"):
                with self.subTest(job=name, state=state):
                    self.assertNotEqual(run({**full, name: {"result": state}}), 0)
        del full["native"]
        self.assertNotEqual(run(full), 0)
