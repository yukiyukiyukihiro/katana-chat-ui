"""借用targetに残った旧画像を除き、今回のLinux実行と保存済み原画を照合する。"""
import json
from pathlib import Path
import re

from scripts.verification.records import digest
from .mac_ui import native_baselines, unique, valid_native


def checked(files, path):
    row = files[path]
    saved = Path(row['saved'])
    if saved.is_symlink() or not saved.is_file() or digest(saved) != row['sha256']:
        raise ValueError('changed native evidence')
    return saved


def read(files, path):
    return json.loads(checked(files, path).read_bytes(), object_pairs_hook=unique)


def select(files, target, run):
    candidates = []
    for path in files:
        if path.name != 'run.json' or not path.parent.name.startswith('lifecycle-'):
            continue
        parent = path.parent.parent
        if parent != target and not (parent.parent == target and re.fullmatch(r'run\.[a-zA-Z0-9]+', parent.name)):
            continue
        state = read(files, path)
        if state.get('verification_id') == run['run_id']:
            candidates.append((path, state))
    path, state = candidates[0] if len(candidates) == 1 else (None, None)
    if not path:
        raise ValueError('one native matrix required for the current run')
    if (state['schema'] != 'kcu-matrix-lifecycle-v1' or state['mode'] != 'matrix'
            or path.parent.name != 'lifecycle-' + state['cohort'] or state['exit'] != 0
            or state['source_unchanged'] is not True or state['source_before'] != state['source_after']
            or state['source_after']['identity'] != run['source_after']):
        raise ValueError('native run identity or status differs')
    return path, state


def native_receipt(run, rows):
    target = Path(run['target']['path']) / 'native-harness-screenshots'
    files = {}
    for row in rows:
        path = Path(row['original'])
        if path.is_relative_to(target):
            if path in files or '..' in path.parts:
                raise ValueError('ambiguous native evidence')
            files[path] = row
    path, state = select(files, target, run)
    folder = path.parent.parent
    image, = read(files, folder / 'docker-image.json')
    phase = read(files, path.parent / 'matrix.json')
    volumes = read(files, path.parent / 'native-volume-result.json')
    if (image['Id'] != state['image_id'] or phase not in state['phases']
            or image['Id'] not in phase['argv'] or phase['argv'][-1] != 'matrix'
            or any(p['exit'] or p['signals'] or p['descendants_active'] for p in state['phases'])
            or volumes['cohort'] != state['cohort'] or volumes['state'] != 'finished'
            or set(volumes['removed']) != set(volumes['planned'])):
        raise ValueError('native command, image or cleanup differs')
    summary = read(files, folder / 'summary.json')
    images = native_baselines()
    if (summary['status'] != 'passed' or summary['architecture'] != 'aarch64'
            or set(summary['images']) != set(images)):
        raise ValueError('Linux summary incomplete')
    for key, expected in images.items():
        file = key + '/native-' + key.split('/')[1] + '.png'
        checked(files, folder / file)
        if (files[folder / file]['sha256'] != expected['sha256']
                or summary['images'][key] != dict(expected, path='/artifacts/' + file)):
            raise ValueError('Linux screenshot mismatch')
    result = dict(os=image['Os'], arch=image['Architecture'], image_id=image['Id'],
                  run_sha256=files[path]['sha256'], images=images)
    if not valid_native(result):
        raise ValueError('wrong Linux image')
    return result
