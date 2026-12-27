"""Apple Silicon の既存検査を PR と照合する。実行元はベースコミット限定。"""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
from datetime import datetime

REPO = 'yukiyukiyukihiro/katana-chat-ui'
MARKER = '<!-- kcu-mac-ui-v1 -->\n'
SCOPE = ['manual-ui-check', 'storybook-check', 'host-e2e', 'harness-screenshot-check']
AGE = 24 * 60 * 60
EXAMPLES = Path('scripts/screenshot/examples')
NATIVE = Path('scripts/screenshot/linux/baselines/aarch64.json')


def api(path):
    raw = subprocess.check_output(
        ['gh', 'api', '--hostname', 'github.com', f'repos/{REPO}/{path}'], timeout=20)
    return json.loads(raw)


def git(*args):
    return subprocess.check_output(['git', '--no-replace-objects', *args], text=True).strip()


def unique(pairs):
    data = dict(pairs)
    if len(data) != len(pairs):
        raise ValueError('duplicate keys')
    return data


def baselines(major):
    # Rust 側と同じく、出力を比較する前に OS ごとの基準を一つ選ぶ。
    if type(major) is not int or major < 11:
        raise ValueError('invalid macOS version')
    images = {}
    for path in sorted(EXAMPLES.glob('*.json')):
        if path.is_symlink() or not path.is_file():
            raise ValueError('invalid screenshot request')
        request = json.loads(path.read_bytes(), object_pairs_hook=unique)
        name = request['output_name']
        if not re.fullmatch(r'[A-Za-z0-9_-]+\.png', name) or name in images:
            raise ValueError('invalid or duplicate screenshot')
        key = 'baseline_sha256_macos26_arm64' if major == 26 else 'baseline_sha256'
        images[name] = request.get(key, request['baseline_sha256'])
        if not re.fullmatch('[0-9a-f]{64}', images[name]):
            raise ValueError('invalid screenshot reference')
    if not images:
        raise ValueError('no screenshot requests')
    return images


def native_baselines():
    data = json.loads(NATIVE.read_bytes(), object_pairs_hook=unique)
    scenarios = data['scenarios']
    required = {s + '-chat' for s in ('empty', 'standard', 'thinking', 'narrow', 'tall')}
    if data['architecture'] != 'aarch64' or set(scenarios) != required:
        raise ValueError('incomplete Linux scenarios')
    images = {}
    for name, case in scenarios.items():
        size = [case['viewport'][k] for k in ('width', 'height')]
        if set(case['sha256']) != {'egui', 'floem', 'gpui'} or not all(type(v) is int and v > 0 for v in size):
            raise ValueError('invalid Linux hosts or viewport')
        for host, sha in case['sha256'].items():
            if not re.fullmatch('[0-9a-f]{64}', sha):
                raise ValueError('invalid Linux image reference')
            images[name + '/' + host] = dict(dimensions=size, sha256=sha)
    return images


def valid_native(data):
    return (isinstance(data, dict)
            and set(data) == {'os', 'arch', 'image_id', 'run_sha256', 'images'}
            and data['os'] == 'linux' and data['arch'] == 'arm64'
            and re.fullmatch('sha256:[0-9a-f]{64}', data['image_id'])
            and re.fullmatch('[0-9a-f]{64}', data['run_sha256'])
            and data['images'] == native_baselines())


def valid(comment, owner, expected, now, native=False):
    try:
        body = comment['body']
        if (comment['user']['id'] != owner or comment['user']['type'] != 'User'
                or comment['created_at'] != comment['updated_at'] or not body.startswith(MARKER)):
            return False
        submitted = datetime.fromisoformat(comment['created_at'].replace('Z', '+00:00'))
        if submitted.tzinfo is None:
            return False
        data = json.loads(body[len(MARKER):], object_pairs_hook=unique)
        completed = data.pop('completed')
        log = data.pop('log_sha256')
        run = data.pop('run_sha256')
        images = data.pop('images')
        major = data.pop('macos_major')
        linux = data.pop('native', None)
        return (type(completed) is int and now - AGE <= completed <= submitted.timestamp() <= now
                and (not native or valid_native(linux))
                and all(re.fullmatch('[0-9a-f]{64}', value) for value in (log, run))
                and type(data['pr']) is int and data == expected and images == baselines(major))
    except (KeyError, AttributeError, TypeError, ValueError, RecursionError):
        return False


def expected_payload(pr, base, head, tree):
    return dict(repo=REPO, pr=pr, base=base, head=head, tree=tree, command='just release-verify',
                os='Darwin', arch='arm64', rust='1.100.1', checks=SCOPE, outcome='success')


def latest(number, owner):
    # 最新の保守者申告だけを採用し、古い成功には戻らない。
    comments = api(f'issues/{number}/comments?per_page=100')
    matches = [c for c in comments if c['user']['id'] == owner and c['body'].startswith(MARKER)]
    if not matches or len(comments) >= 100:
        return None
    return max(matches, key=lambda row: row['id'])


def classify(event):
    repo = event['repository']
    number = event['number']
    pr = event['pull_request']
    head, base = pr['head']['sha'], pr['base']['sha']
    if (repo['full_name'] != REPO or repo['fork'] or type(number) is not int or number < 1
            or any(pr[key]['repo']['full_name'] != REPO for key in ('head', 'base'))
            or not all(re.fullmatch('[0-9a-f]{40}', ref) for ref in (base, head))):
        return 'execute'
    git('merge-base', '--is-ancestor', base, head)
    tree = git('rev-parse', head + '^{tree}')
    if git('rev-parse', 'HEAD^{tree}') != tree:
        return 'execute'
    expected = expected_payload(number, base, head, tree)
    owner = repo['owner']['id']
    current = latest(number, owner)
    if not current or not valid(current, owner, expected, time.time()):
        return 'execute'
    live = api(f'pulls/{number}')
    # 投稿の同一性と有効性を再検査する。GitHub の表示用フィールドは取得ごとに異なる。
    again = latest(number, owner)
    if not (again is not None and valid(again, owner, expected, time.time())
            and all(again[k] == current[k] for k in ('id', 'created_at', 'updated_at', 'body'))
            and live['state'] == 'open'
            and all(live[key]['sha'] == pr[key]['sha'] for key in ('base', 'head'))):
        return 'execute'
    return 'both' if valid(again, owner, expected, time.time(), native=True) else 'verified'


if __name__ == '__main__':
    try:
        result = classify(json.loads(Path(os.environ['GITHUB_EVENT_PATH']).read_bytes()))
    except (OSError, ValueError, KeyError, TypeError, AttributeError, subprocess.SubprocessError) as error:
        print('Mac evidence unavailable, running UI on macOS:', type(error).__name__, file=sys.stderr)
        result = 'execute'
    print(result)
