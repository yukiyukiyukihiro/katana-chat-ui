"""Lifecycle success, nonzero exit, signal and evidence failures."""
from contextlib import redirect_stderr
import io
import json
import os
from pathlib import Path
import signal
import sys
from unittest.mock import patch

from .plans import capacity, commands
from .processes import run_phase
from .run import execute, report_failure
from .test_support import CheckoutCase


class RunTests(CheckoutCase):
    def test_only_the_last_twelve_complete_acp_markers_supplement_thirty_lines(self):
        output = self.output()
        lines = [f'ACP mode=success wait=options elapsed_ms={i} peer_ms=start@0' for i in range(14)]
        tail = ['ordinary'] * 30
        (output / 'phase-0.log').write_text('\n'.join(lines + tail))
        messages = io.StringIO()
        with redirect_stderr(messages):
            report_failure(output, {'phases': [{}]})
        self.assertEqual(messages.getvalue().splitlines(),
                         ['verification | ' + line for line in lines[2:] + tail])

    def test_actions_keeps_only_safe_acp_diagnostics_outside_the_tail(self):
        marker = 'ACP mode=success wait=options elapsed_ms=5012 peer_ms=start@0,initialize@2,sent@4'
        tail = 'ACP mode=disconnect wait=session/close elapsed_ms=5001 peer_ms=no-start-marker'
        messages = io.StringIO()
        with patch.dict(os.environ, GITHUB_ACTIONS='true'), redirect_stderr(messages):
            code, _, _ = self.run_command(
                f'print({marker!r}); print({marker!r} + ",private@2"); '
                f'print("x"*8192 + {tail!r}); print("y"*9000); print({tail!r}); raise SystemExit(17)')
        self.assertEqual(code, 17)
        self.assertEqual(messages.getvalue().count(marker), 1)
        self.assertEqual(messages.getvalue().count(tail), 1)
        self.assertNotIn('private', messages.getvalue())

    def test_actions_reports_failed_phase_without_interpreting_workflow_commands(self):
        messages = io.StringIO()
        with patch.dict(os.environ, GITHUB_ACTIONS='true'), redirect_stderr(messages):
            code, _, _ = self.run_command(
                'print("::warning::fixture"); print("##[error]fixture"); raise SystemExit(17)')
        self.assertEqual(code, 17)
        self.assertIn('fixture', messages.getvalue())
        self.assertNotIn('::warning::', messages.getvalue())
        self.assertNotIn('##[error]', messages.getvalue())

    def test_actions_reports_capacity_failure_before_first_phase(self):
        messages = io.StringIO()
        with patch('scripts.verification.plans.shutil.disk_usage') as usage:
            usage.return_value.free = 123
            with self.assertRaisesRegex(OSError, '123 bytes available, 25.0 GiB required'):
                capacity(self.root, '25')
            with redirect_stderr(messages):
                code = execute(self.root, [['just']], dict(os.environ, GITHUB_ACTIONS='true',
                               CARGO_TARGET_DIR=str(self.root/'target'), KCU_VERIFY_FREE_FLOOR_GIB='25'))
        self.assertEqual(code, 2)
        self.assertIn('123 bytes available', messages.getvalue())

    def run_command(self, source):
        environment = dict(os.environ, KCU_VERIFY_FREE_FLOOR_GIB='0')
        environment.pop('CARGO_TARGET_DIR', None)
        environment.pop('KCU_VERIFY_PRIOR_RECEIPTS', None)
        with patch('scripts.verification.resources.shutil.which', return_value=None):
            result = execute(self.root, [[sys.executable, '-B', '-c', source]], environment)
        receipts = list((self.root / 'tmp/verification/managed-runs').glob('*/run.json'))
        self.assertEqual(len(receipts), 1)
        return result, json.loads(receipts[0].read_text()), receipts[0].parent

    def test_success_saves_artifact_log_and_removes_target(self):
        code, receipt, output = self.run_command(
            'import os,pathlib; p=pathlib.Path(os.environ["CARGO_TARGET_DIR"]); '
            '(p/"result.profraw").write_bytes(b"profile"); print("finished")')
        self.assertEqual(code, 0, receipt)
        self.assertEqual(receipt['state'], 'finished')
        self.assertEqual(receipt['cleanup'], 'owned-target-removed')
        self.assertFalse(Path(receipt['target']['path']).exists())
        self.assertEqual((output / 'phase-0.log').read_text().strip(), 'finished')
        self.assertEqual((output / 'target-evidence/result.profraw').read_bytes(), b'profile')

    def test_command_failure_preserves_exit_and_still_cleans(self):
        code, receipt, _ = self.run_command('raise SystemExit(17)')
        self.assertEqual(code, 17)
        self.assertEqual(receipt['command_exit'], 17)
        self.assertEqual(receipt['cleanup'], 'owned-target-removed')

    def test_artifact_save_failure_prevents_cleanup(self):
        with patch('scripts.verification.run.preserve', side_effect=OSError('fixture save error')):
            code, receipt, _ = self.run_command('print("done")')
        self.assertEqual(code, 3)
        self.assertEqual(receipt['command_exit'], 0)
        self.assertEqual(receipt['state'], 'retained')
        self.assertTrue(Path(receipt['target']['path']).is_dir())

    def test_signal_forwarding_records_interruption_and_reaps_child(self):
        command = [sys.executable, '-B', '-c',
                   'import os,signal; os.kill(os.getppid(),signal.SIGTERM); signal.pause()']
        record = run_phase(command, self.root, dict(os.environ), self.root / 'signal.log')
        self.assertEqual(record['exit'], -signal.SIGTERM)
        self.assertEqual(record['signals'], [signal.SIGTERM])
        self.assertFalse(record['descendants_active'])

    def test_capacity_floor_is_not_silently_lowered(self):
        with self.assertRaises(OSError):
            capacity(self.root, '1000000000')
        for invalid in ['NaN', '-1', 'inf']:
            with self.assertRaises(ValueError):
                capacity(self.root, invalid)

    def test_release_plans_keep_one_just_graph_and_original_deduplication(self):
        self.assertEqual(commands('release-verify', 'v0.2.3'), [
            ['just', 'VERSION=v0.2.3', '_release-verify']])
        self.assertEqual(commands('release-check', 'v0.2.3')[-1],
                         ['just', 'VERSION=v0.2.3', '_release-check'])
