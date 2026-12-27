"""全量検査の先行条件と、並行実行時の失敗伝播を固定する。"""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from scripts.verification import run as verification


ROOT = Path(__file__).resolve().parents[2]
MAC = '_release-verify-macos'
LINUX = '_release-verify-native-linux-aarch64'
FANOUT = '_release-verify-platforms'


class ReleaseScheduleTests(unittest.TestCase):
    def test_incompatible_local_tools_stop_before_managed_build(self):
        with patch.object(verification, 'exclusive'), patch.object(verification, 'execute') as build, \
                patch.object(verification.sys, 'platform', 'darwin'), patch.dict(os.environ, {}, clear=True), \
                patch.object(verification.subprocess, 'run') as check:
            check.return_value.returncode = 2
            for kind in ('release-verify', 'release-check', 'release-verify-macos', 'release-check-macos'):
                self.assertEqual(verification.main(['--kind', kind, '--version', '0.4.0']), 2)
            self.assertEqual(check.call_count, 4)
            self.assertEqual(check.call_args.args[0][-2:], ['scripts/coverage/capture.py', '--check-toolchain'])
            build.assert_not_called()
            check.return_value.returncode = 0
            build.return_value = 0
            self.assertEqual(verification.main(['--kind', 'release-verify', '--version', '0.4.0']), 0)
            build.assert_called_once()
            self.assertEqual(build.call_args.args[1], [['just', 'VERSION=0.4.0', '_release-verify']])

    def test_actual_dependencies_keep_admission_before_both_platforms(self):
        raw = subprocess.check_output(['just', '--dump', '--dump-format', 'json'], cwd=ROOT)
        recipes = json.loads(raw)['recipes']

        def prerequisites(name):
            return [dep['recipe'] for dep in recipes[name]['dependencies']]

        self.assertEqual(prerequisites('_release-verify'), ['check-macos', FANOUT])
        self.assertEqual(prerequisites(FANOUT), [MAC, LINUX])
        self.assertIn('parallel', recipes[FANOUT]['attributes'])
        self.assertNotIn('parallel', recipes['_release-verify']['attributes'])
        self.assertEqual(prerequisites(MAC), ['check-macos', 'coverage'])
        self.assertEqual(prerequisites(LINUX), ['check-native-linux-aarch64'])
        self.assertEqual(prerequisites('check-native-linux-aarch64'),
                         ['recheck-admission', 'harness-native-linux-matrix-check'])
        self.assertEqual(prerequisites('check-macos')[:2],
                         ['recheck-admission-quality', 'recheck-admission'])

    def test_admission_runs_once_and_each_failure_is_fatal(self):
        release = (ROOT / 'just/release.just').read_text()
        start = release.index('[private]\n_release-verify:')
        end = release.index('\n\n', release.index(FANOUT + ':', start))
        schedule = release[start:end]
        steps = f"""
check-macos: recheck-admission
recheck-admission:
    @echo pre >> steps && test "$FAIL" != pre
{MAC}: check-macos
    @echo mac >> steps && test "$FAIL" != mac
{LINUX}: recheck-admission
    @echo linux >> steps && test "$FAIL" != linux
"""
        for failure in ('pre', 'mac', 'linux', ''):
            with self.subTest(failure=failure), tempfile.TemporaryDirectory() as tmp:
                (Path(tmp) / 'Justfile').write_text(schedule + '\n' + steps)
                run = subprocess.run(['just', '--jobs', '2', '_release-verify'], cwd=tmp,
                                     env=dict(os.environ, FAIL=failure), capture_output=True)
                self.assertEqual(run.returncode == 0, not failure, run.stderr)
                order = (Path(tmp) / 'steps').read_text().splitlines()
                self.assertEqual(order[0], 'pre')
                self.assertEqual(order.count('pre'), 1)
                if failure == 'pre':
                    self.assertEqual(order, ['pre'])
                elif not failure:
                    self.assertCountEqual(order, ['pre', 'mac', 'linux'])
                else:
                    self.assertIn(failure, order)
