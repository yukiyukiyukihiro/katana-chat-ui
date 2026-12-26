import json
import unittest
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).parent))
import probe

from probe import complete_json_lines


HIDE = '''signal time=101 sender=org.freedesktop.IBus path=/org/freedesktop/IBus/InputContext_1;
   interface=org.freedesktop.IBus.InputContext; member=HidePreeditText
'''


class TraceRecords(unittest.TestCase):
    def test_inflight_suffix_does_not_hide_previous_complete_record(self):
        self.assertEqual(
            complete_json_lines('{"kind":"command","seq":1}\n{"kind":"up'),
            [{'kind': 'command', 'seq': 1}],
        )

    def test_final_newline_admits_the_record(self):
        self.assertEqual(complete_json_lines('{"draft":"日本語"}\n'), [{'draft': '日本語'}])

    def test_complete_malformed_record_is_not_silently_ignored(self):
        with self.assertRaises(json.JSONDecodeError):
            complete_json_lines('{"draft" "日本語"}\n')

    def test_state_protocol_ignores_only_incomplete_final_line(self):
        text = ('noise\n'
                'KCU_IME_STATE {"kind":"ime-state","source":"egui-kuc-runtime-frame",'
                '"seq":1,"observed_at":101.0,"marked":true}\n'
                'KCU_IME_STATE {"kind":"ime-state"')
        self.assertEqual(len(probe.complete_state_lines(text)), 1)

    def test_state_protocol_rejects_malformed_complete_or_error_lines(self):
        with self.assertRaises(json.JSONDecodeError):
            probe.complete_state_lines('KCU_IME_STATE {"kind"\n')
        with self.assertRaises(ValueError):
            probe.complete_state_lines('KCU_IME_STATE_ERROR source=egui\n')

    def test_state_path_can_be_read_while_writer_is_open_and_ignores_partial_tail(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'app.log'
            with path.open('w') as writer:
                writer.write(
                    'KCU_IME_STATE {"kind":"ime-state","source":"egui-kuc-runtime-frame",'
                    '"seq":0,"observed_at":101.0,"marked":true}\n'
                )
                writer.write('KCU_IME_STATE {"kind":"ime-state"')
                writer.flush()
                self.assertEqual(len(probe.state_events(path)), 1)

    def test_state_protocol_rejects_nonfinite_negative_and_nonmonotonic_values(self):
        base = ('KCU_IME_STATE {"kind":"ime-state",'
                '"source":"egui-kuc-runtime-frame",')
        for suffix in (
            '"seq":0,"observed_at":NaN,"marked":true}\n',
            '"seq":0,"observed_at":Infinity,"marked":true}\n',
            '"seq":0,"observed_at":-1.0,"marked":true}\n',
            '"seq":-1,"observed_at":101.0,"marked":true}\n',
            '"seq":0,"observed_at":101.0,"marked":true}\n'
            + base + '"seq":0,"observed_at":102.0,"marked":false}\n',
        ):
            with self.assertRaises(ValueError):
                probe.complete_state_lines(base + suffix)

    def test_ibus_without_active_context_fails_closed(self):
        self.assertFalse(probe.cancel_ibus_state(
            HIDE, 0, 100.0, None
        )['cleared'])
