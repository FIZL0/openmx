"""B177: the idle-release loop, on the installed agent-runner, in a throwaway repo.

Run with the python of the installed agent-runner:
    ~/.local/share/uv/tools/agent-runner/bin/python loop_repro.py
"""
import datetime as dt
import json
import os
import subprocess
import tempfile
from pathlib import Path

tmp = Path(tempfile.mkdtemp(prefix='b177-'))
repo = tmp / 'proj'
os.environ['AGENT_RUNNER_DEVICES'] = str(tmp / 'devices')
os.environ['AGENT_RUNNER_REPO'] = str(repo)

import agent_runner
from agent_runner import autorelease as A, outcome_release as O, state

TOML = '[run]\ntest = "true"\nremote = false\nmin_free_gb = 0\nauto_release = { every = 20, idle = true }\n'


def git(*a):
    subprocess.run(['git', *a], cwd=repo, check=True, capture_output=True)


def put(name, text):
    f = repo / name
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_text(text, encoding='utf-8')


put('plan/TODO.md', '# TODO\n\n### Next\n\n### Parked\n\n### Stretch\n')
put('plan/DONE.md', '# DONE\n')
put('runner.toml', TOML)
put('.gitignore', '.runner/\n')
put('game.txt', 'v1\n')
git('init', '-q', '-b', 'main')
git('add', '-A')
git('commit', '-qm', 'start')
git('tag', 'v0.1.0')
state.init(repo)
print('agent-runner', agent_runner.__version__)

# A task that lands only a journal, after the tag.
put('journal/2026-01-01-B1-false-alarm/README.md', 'no change\n')
git('add', '-A')
git('commit', '-qm', 'B1: journal only')
events = state.C.notes('events.jsonl')
events.parent.mkdir(parents=True, exist_ok=True)
stamp = (dt.datetime.now() + dt.timedelta(seconds=2)).isoformat(timespec='seconds')
events.write_text(json.dumps({'time': stamp, 'kind': state.EV_LANDED, 'id': 'B1', 'text': 'B1'}) + '\n')
print('1. counted as landed since the release (want []):', A.landed_since_release('main'))
tid = A.auto_release('main', idle=True)
print("2. idle release queued for it (want ''):", repr(tid))

# The release task ends with nothing to release, and lands.
put('plan/DONE.md', '# DONE\n- [x] **V9** Release\n')
O.pend_release(state.C, 'V9', 'Release')
filed = []
now = dt.datetime.now().timestamp()
for t in (now, now + O.RELEASE_WAIT + 1):
    O.check_releases(state.C, now=t, released=lambda s: ('pending', ''), add=lambda a: filed.append(a) or 'B2')
print('3. fix tasks filed after the wait (want []):', filed)
