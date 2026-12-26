import json
import math
import re


STATE_SOURCES = {
    'egui': ('egui-kuc-runtime-frame',),
    'floem': ('floem-kuc-runtime-frame',),
    'gpui': ('gpui-kuc-runtime-frame', 'gpui-native-marked-range'),
}


def complete_json_lines(text):
    # writerが未flushの末尾だけを保留し、完結した壊れたrecordはエラーにする。
    return [json.loads(line) for line in text.splitlines(keepends=True)
            if line.endswith('\n') and line.strip()]


def trace_events(path):
    if not path.exists():
        return []
    return complete_json_lines(path.read_text())


def complete_state_lines(text):
    records = []
    last_sequence = {}
    for line in text.splitlines(keepends=True):
        if not line.endswith('\n') or not line.strip():
            continue
        record = line.rstrip('\r\n')
        if not record.startswith('KCU_IME_STATE '):
            if record.startswith('KCU_IME_STATE'):
                raise ValueError('invalid KCU_IME_STATE diagnostic line')
            continue
        payload = json.loads(record[len('KCU_IME_STATE '):])
        if not isinstance(payload, dict) or payload.get('kind') != 'ime-state':
            raise ValueError('invalid KCU_IME_STATE record')
        if not isinstance(payload.get('source'), str) or not payload['source']:
            raise ValueError('invalid KCU_IME_STATE source')
        if type(payload.get('seq')) is not int or payload['seq'] < 0:
            raise ValueError('invalid KCU_IME_STATE sequence')
        if (type(payload.get('observed_at')) not in (int, float)
                or isinstance(payload['observed_at'], bool)
                or not math.isfinite(payload['observed_at'])
                or payload['observed_at'] < 0):
            raise ValueError('invalid KCU_IME_STATE timestamp')
        if type(payload.get('marked')) is not bool:
            raise ValueError('invalid KCU_IME_STATE marked state')
        previous = last_sequence.get(payload['source'])
        if previous is not None and payload['seq'] <= previous:
            raise ValueError('non-monotonic KCU_IME_STATE sequence')
        last_sequence[payload['source']] = payload['seq']
        records.append(payload)
    return records


def state_events(path):
    if not path.exists():
        return []
    return complete_state_lines(path.read_text())


def ibus_signal_blocks(text):
    return [block for block in re.split(r'(?=^signal time=)', text, flags=re.MULTILINE)
            if block.startswith('signal time=')]


def ibus_signal_time(block):
    match = re.search(r'^signal time=([0-9]+(?:\.[0-9]+)?)', block, flags=re.MULTILINE)
    return float(match.group(1)) if match else None


def ibus_context_path(block):
    match = re.search(r'\bpath=([^;\s]+)', block)
    return match.group(1) if match else None


def latest_input_context(blocks):
    for block in reversed(blocks):
        if 'interface=org.freedesktop.IBus.InputContext;' in block:
            context = ibus_context_path(block)
            if context is not None:
                return context
    return None


def cancel_ibus_state(text, baseline_signal_count, minimum_signal_time, context_path):
    if context_path is None:
        return {'hide_preedit': 0, 'empty_preedit': 0, 'cleared': False}
    fresh = ibus_signal_blocks(text)[baseline_signal_count:]
    input_context = [block for block in fresh
                     if 'interface=org.freedesktop.IBus.InputContext;' in block
                     and ibus_signal_time(block) is not None
                     and ibus_signal_time(block) >= minimum_signal_time
                     and ibus_context_path(block) == context_path]
    preedit_members = ('HidePreeditText', 'ShowPreeditText', 'UpdatePreeditText')
    for block in input_context:
        member = re.search(r'member=([^\s]+)', block)
        if member and 'Preedit' in member.group(1) and member.group(1) not in preedit_members:
            raise ValueError('unknown IBus preedit state member')
    preedit = [block for block in input_context
               if any(f'member={member}' in block for member in preedit_members)]
    hide = [block for block in preedit if 'member=HidePreeditText' in block]
    empty = [block for block in preedit
             if 'member=UpdatePreeditText' in block
             and 'string ""' in block
             and re.search(r'\n\s*boolean false\s*$', block)]
    latest = preedit[-1] if preedit else ''
    latest_is_empty = bool('member=UpdatePreeditText' in latest
                           and 'string ""' in latest
                           and re.search(r'\n\s*boolean false\s*$', latest))
    return {'hide_preedit': len(hide), 'empty_preedit': len(empty),
            'cleared': bool(hide) and ('member=HidePreeditText' in latest or latest_is_empty)}


def latest_host_marked_state(
    events, minimum_observed_at=0.0, minimum_sequence=-1, source=None
):
    states = [event for event in events
              if event.get('kind') == 'ime-state'
              and (source is None or event.get('source') == source)
              and type(event.get('marked')) is bool
              and type(event.get('observed_at')) in (int, float)
              and not isinstance(event.get('observed_at'), bool)
              and event['observed_at'] >= minimum_observed_at
              and type(event.get('seq')) is int
              and event['seq'] > minimum_sequence]
    return max(states, key=lambda event: (event['seq'], event['observed_at']), default=None)


def host_marked_state_cleared(
    events, baseline_event_count, minimum_observed_at, baseline_sequence, sources
):
    fresh = events[baseline_event_count:]
    return all(
        (state := latest_host_marked_state(
            fresh, minimum_observed_at, baseline_sequence.get(source, -1), source
        )) is not None and state['marked'] is False
        for source in sources
    )


def cancellation_state(
    bus_log, state_log, bus_baseline, state_baseline, minimum_observed_at, context_path,
    baseline_sequence, sources
):
    ibus = cancel_ibus_state(
        bus_log.read_text(), bus_baseline, minimum_observed_at, context_path
    )
    if not ibus['cleared']:
        return None
    states = state_events(state_log)
    if not host_marked_state_cleared(
        states, state_baseline, minimum_observed_at, baseline_sequence, sources
    ):
        return None
    host = {source: latest_host_marked_state(
        states[state_baseline:], minimum_observed_at,
        baseline_sequence.get(source, -1), source
    ) for source in sources}
    return {'ibus': ibus, 'host': host}
