"""Exercise a real Mozc/XIM session only inside a private Xvfb container."""
import hashlib
import json
import os
import subprocess
import time
from ime_observations import (
    STATE_SOURCES,
    cancel_ibus_state,
    cancellation_state,
    complete_json_lines,
    complete_state_lines,
    host_marked_state_cleared,
    ibus_signal_blocks,
    latest_host_marked_state,
    latest_input_context,
    state_events,
)
from ime_window import OUT, WINDOWS, capture, commands, find_window, key, run, wait_for


def probe(vendor):
    state = OUT / (vendor + '-state')
    state.mkdir()
    trace = OUT / (vendor + '-host.jsonl')
    bus_log = OUT / (vendor + '-ibus.log')
    app_log = OUT / (vendor + '-app.log')
    env = dict(os.environ, KCU_TRACE_PATH=str(trace), KCU_IME_STATE_TRACE='1')
    images = []
    result = {'vendor': vendor, 'status': 'running', 'images': images}
    with app_log.open('x') as log, bus_log.open('x') as bus_output:
        monitor = subprocess.Popen(['dbus-monitor', '--address', run('ibus', 'address'),
                                    "type='signal'"], stdout=bus_output, stderr=subprocess.STDOUT)
        process = subprocess.Popen(['/target/release/manual-host-' + vendor], cwd=state,
                                   env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            window = wait_for(lambda: find_window(vendor), 'native window', process)
            subprocess.run(['xdotool', 'windowactivate', '--sync', window], check=True)
            subprocess.run(['xdotool', 'mousemove', '--window', window, '640', '780', 'click', '1'], check=True)
            images.append(capture(window, vendor + '-before', process))
            before = commands(trace)
            # fresh HOMEのMozc設定がひらがなで起動する。状態は実preedit/commitで検査する。
            subprocess.run(['xdotool', 'type', '--clearmodifiers', '--delay', '60', 'nihongo'], check=True)
            images.append(capture(window, vendor + '-preedit', process))
            result['commands_after_preedit'] = commands(trace)[len(before):]
            key('space')
            images.append(capture(window, vendor + '-conversion', process))
            result['commands_before_commit'] = commands(trace)[len(before):]
            key('Return')
            wait_for(lambda: any('DraftChanged("日本語")' == c for c in commands(trace)),
                     'real Japanese commit', process)
            images.append(capture(window, vendor + '-committed', process))
            committed = commands(trace)[len(before):]
            assert [c for c in committed if 'DraftChanged' in c] == ['DraftChanged("日本語")'], committed
            assert not any('Action(Submit)' in c for c in committed), committed
            assert not any('DraftChanged' in c for c in result['commands_before_commit']), result
            preedit_started_at = time.time()
            subprocess.run(['xdotool', 'type', '--clearmodifiers', '--delay', '60', 'tesuto'], check=True)
            images.append(capture(window, vendor + '-cancel-preedit', process))
            state_before_cancel = state_events(app_log)
            pre_cancel_states = {
                source: latest_host_marked_state(
                    state_before_cancel, preedit_started_at, source=source
                )
                for source in STATE_SOURCES[vendor]
            }
            result['cancel_preedit_host_state'] = pre_cancel_states
            result['cancel_preedit_started_at'] = preedit_started_at
            if any(state is None or state['marked'] is not True
                   for state in pre_cancel_states.values()):
                raise AssertionError('fresh host marked=true state is missing before Escape')
            cancel_bus_blocks = ibus_signal_blocks(bus_log.read_text())
            cancel_bus_baseline = len(cancel_bus_blocks)
            cancel_context = latest_input_context(cancel_bus_blocks)
            cancel_state_baseline = len(state_before_cancel)
            cancel_sequence = {
                source: max(
                    (event['seq'] for event in state_before_cancel
                     if event.get('source') == source and type(event.get('seq')) is int),
                    default=-1,
                )
                for source in STATE_SOURCES[vendor]
            }
            cancel_observed_at = time.time()
            result['cancel_fence'] = {
                'context_path': cancel_context,
                'bus_baseline_signal_count': cancel_bus_baseline,
                'host_baseline_event_count': cancel_state_baseline,
                'minimum_observed_at': cancel_observed_at,
                'baseline_sequences': cancel_sequence,
                'expected_sources': list(STATE_SOURCES[vendor]),
            }
            key('Escape')
            cancellation = wait_for(
                lambda: cancellation_state(
                    bus_log, app_log, cancel_bus_baseline, cancel_state_baseline,
                    cancel_observed_at, cancel_context, cancel_sequence,
                    STATE_SOURCES[vendor],
                ),
                'fresh real IBus and host cancellation state', process)
            result['cancel_capture_started_at'] = time.time()
            images.append(capture(window, vendor + '-cancelled', process))
            result['cancel_capture_finished_at'] = time.time()
            final_host = state_events(app_log)[cancel_state_baseline:]
            if not host_marked_state_cleared(
                final_host, 0, cancel_observed_at, cancel_sequence, STATE_SOURCES[vendor]
            ):
                raise AssertionError('host marked state was not false after cancelled capture')
            final_states = {
                source: latest_host_marked_state(
                    final_host, cancel_observed_at, cancel_sequence[source], source
                ) for source in STATE_SOURCES[vendor]
            }
            result['cancel_post_capture_host_state'] = final_states
            final = commands(trace)[len(before):]
            assert final == committed, final
            result.update(status='passed', committed_text='日本語', exact_commit_count=1,
                          submit_count=0, cancel_preserves_committed_draft=True,
                          cancel_ibus_signals=cancellation['ibus'],
                          cancel_host_marked=any(
                              state['marked'] for state in final_states.values()),
                          cancel_host_state=cancellation['host'],
                          final_commands=final)
        except BaseException as error:
            result.update(status='failed', error=str(error), final_commands=commands(trace))
        finally:
            process.terminate()
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
            monitor.terminate()
            monitor.wait(timeout=10)
    result['ibus_log_sha256'] = hashlib.sha256(bus_log.read_bytes()).hexdigest()
    if result['status'] == 'passed':
        native = [block for block in ibus_signal_blocks(bus_log.read_text())
                  if 'interface=org.freedesktop.IBus.InputContext;' in block]
        preedit = [block for block in native if 'member=UpdatePreeditText' in block
                   and 'string "にほんご"' in block]
        conversion = [block for block in native if 'member=UpdatePreeditText' in block
                      and 'string "日本語"' in block]
        commit = [block for block in native if 'member=CommitText' in block
                  and 'string "日本語"' in block]
        cancel_preedit = [block for block in native if 'member=UpdatePreeditText' in block
                          and 'string "てすと"' in block]
        result['native_ime_signals'] = {'preedit': len(preedit), 'conversion': len(conversion),
                                        'commit': len(commit), 'cancel_preedit': len(cancel_preedit)}
        if not (preedit and conversion and len(commit) == 1 and cancel_preedit):
            result.update(status='failed', error='required real InputContext signals are missing')
    (OUT / (vendor + '-result.json')).write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    return result


if __name__ == '__main__':
    assert os.environ.get('KCU_X11_HEADLESS') == '1'
    assert os.environ.get('XMODIFIERS') == '@im=ibus'
    results = [probe(vendor) for vendor in WINDOWS]
    proof = {'platform': 'Linux/aarch64 private Xvfb + real IBus/Mozc',
             'macos_physical_ime': 'not tested by this Linux probe', 'results': results}
    (OUT / 'result.json').write_text(json.dumps(proof, ensure_ascii=False, indent=2) + '\n')
    raise SystemExit(0 if all(r['status'] == 'passed' for r in results) else 1)
