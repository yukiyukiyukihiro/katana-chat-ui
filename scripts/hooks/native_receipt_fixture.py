"""単体テスト用の保存済みLinux検査一式。"""
import json
from pathlib import Path
from unittest.mock import patch

from scripts.hooks import mac_ui
from scripts.verification.records import digest


def native_rows(case, source):
    folder = case.folder / 'native'
    folder.mkdir()
    rows = []

    def save(name, data):
        path = folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(data))
        rows.append(dict(original='/target/native-harness-screenshots/run.abc/' + name,
                         saved=str(path), sha256=digest(path)))
        return rows[-1]['sha256']

    image = 'sha256:' + '1' * 64
    save('docker-image.json', [dict(Os='linux', Architecture='arm64', Id=image)])
    phase = dict(argv=['docker', 'run', image, 'matrix'], exit=0, signals=[], descendants_active=False)
    save('lifecycle-456-7/matrix.json', phase)
    save('lifecycle-456-7/native-volume-result.json',
         dict(cohort='456-7', state='finished', planned=['target', 'cargo'], removed=['cargo', 'target']))
    save('lifecycle-456-7/run.json', dict(schema='kcu-matrix-lifecycle-v1', mode='matrix',
         cohort='456-7', verification_id='123-4', image_id=image, source_unchanged=True, exit=0,
         source_before=dict(identity=source), source_after=dict(identity=source), phases=[phase]))
    scenarios, images = {}, {}
    for name in ('empty', 'standard', 'thinking', 'narrow', 'tall'):
        scenario = name + '-chat'
        hashes = {}
        for host in ('egui', 'floem', 'gpui'):
            key = scenario + '/' + host
            name = key + '/native-' + host + '.png'
            hashes[host] = save(name, key)
            images[key] = dict(sha256=hashes[host], dimensions=[720, 400], path='/artifacts/' + name)
        scenarios[scenario] = dict(viewport=dict(width=720, height=400), sha256=hashes)
    save('summary.json', dict(status='passed', architecture='aarch64', images=images))
    baseline = folder / 'baseline.json'
    baseline.write_text(json.dumps(dict(architecture='aarch64', scenarios=scenarios)))
    case.enterContext(patch.object(mac_ui, 'NATIVE', Path(baseline)))
    return rows
