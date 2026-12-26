import datetime
import hashlib
from pathlib import Path
import subprocess
import time
from ime_observations import trace_events


OUT = Path('/artifacts')
WINDOWS = {'egui': '^katana-chat-ui harness egui$',
           'floem': '^katana-chat-ui harness floem$',
           'gpui': '^katana-chat-ui harness gpui$'}


def run(*args):
    return subprocess.check_output(args, text=True).strip()


def wait_for(query, label, process=None):
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        if process is not None and process.poll() is not None:
            raise RuntimeError('app exited while waiting for ' + label)
        result = query()
        if result:
            return result
        time.sleep(0.1)
    raise RuntimeError('timed out waiting for ' + label)


def commands(path):
    return [e['command'] for e in trace_events(path) if e['kind'] == 'command']


def capture(window, name, process):
    path = OUT / (name + '.png')
    previous = None
    stable = 0

    def frame():
        nonlocal previous, stable
        subprocess.run(['import', '-window', window, str(path)], check=True)
        data = path.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        stable = stable + 1 if digest == previous else 0
        previous = digest
        return stable >= 3 and int(run('identify', '-format', '%k', str(path))) >= 80

    wait_for(frame, name + ' stable image', process)
    data = path.read_bytes()
    geometry = dict(line.split('=', 1) for line in run('xdotool', 'getwindowgeometry', '--shell', window).splitlines())
    x, y = max(0, int(geometry['X']) - 100), max(0, int(geometry['Y']) - 100)
    width, height = int(geometry['WIDTH']) + 200, int(geometry['HEIGHT']) + 300
    # 外部候補windowも同じprivate displayから採取し、app単独captureの遮蔽と区別する。
    scene = OUT / (name + '-scene.png')
    subprocess.run(['import', '-window', 'root', '-crop', f'{width}x{height}+{x}+{y}', str(scene)], check=True)
    return {'path': str(path), 'sha256': hashlib.sha256(data).hexdigest(),
            'dimensions': [int.from_bytes(data[16:20], 'big'), int.from_bytes(data[20:24], 'big')],
            'captured_at': datetime.datetime.now(datetime.timezone.utc).isoformat(),
            'private_display_scene': str(scene)}


def find_window(vendor):
    result = subprocess.run(['xdotool', 'search', '--onlyvisible', '--name', WINDOWS[vendor]],
                            capture_output=True, text=True)
    return result.returncode == 0 and result.stdout.strip().splitlines()[-1]


def key(name):
    subprocess.run(['xdotool', 'key', '--clearmodifiers', name], check=True)
