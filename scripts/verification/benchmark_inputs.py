"""各runnerで7つのlockを同じ条件で比較し、転送込みの所要時間を残す。"""
import os
from pathlib import Path
import platform
import subprocess
import time

from .prepare_image import manifests, project, ROOT
from .restore_inputs import install


def measure(home, offline):
    start = time.monotonic()
    for manifest in manifests(ROOT, project(ROOT)):
        subprocess.run(['cargo', 'fetch', '--locked', '--manifest-path', manifest,
                        *(['--offline'] if offline else [])], check=True,
                       env=dict(os.environ, CARGO_HOME=str(home)), stdout=subprocess.DEVNULL)
    return time.monotonic() - start


def main():
    temp = Path(os.environ['RUNNER_TEMP'])
    archive = temp / 'distribution/cargo-inputs.tar'
    dest = temp / 'from-image'
    download = (time.time_ns() - int(os.environ['START_NS'])) / 1e9
    start = time.monotonic()
    count = install(archive, os.environ['IMAGE_SHA'], ROOT, dest)
    restore = time.monotonic() - start
    offline = measure(dest, True)
    cold = measure(temp / 'empty-home', False)
    warm = measure(dest, True)
    timing = (f'Image {archive.stat().st_size} bytes, transfer {download:.2f}s, '
              f'restore {restore:.2f}s, offline fetch {offline:.2f}s, '
              f'total {download + restore + offline:.2f}s. '
              f'Cold fetch {cold:.2f}s, warm fetch {warm:.2f}s.')
    print(timing)
    with open(os.environ['GITHUB_STEP_SUMMARY'], 'a', encoding='utf-8') as report:
        print(f'### {platform.system()} {platform.machine()} — {count} crates', file=report)
        print(timing, file=report)


if __name__ == '__main__':
    main()
