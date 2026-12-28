"""B184: what the installed agent-runner does two hours after V178 landed, with main's runner.toml and with this branch's.

Files nothing: `add` only prints. Asks GitHub for the latest release. Run in the checkout that has tools/release-check.sh:
    ~/.local/share/uv/tools/agent-runner/bin/python journal/2026-12-28-B184-release-check/v178_check.py
"""
import json
import subprocess
import tempfile
import tomllib
from pathlib import Path
from types import SimpleNamespace

import agent_runner
from agent_runner import config, outcome_release as O, ready

root = Path(__file__).resolve().parents[2]
V178 = int(subprocess.run(['git', 'log', '-1', '--format=%ct', '8d60f0601'], cwd=root, capture_output=True, text=True,
                          check=True).stdout)
config.main_checkout = lambda _: root  # the script is not on main yet
ready._ticked = lambda _: {'V178'}
print('agent-runner', agent_runner.__version__)

after = tomllib.loads((root / 'runner.toml').read_text())['run']
before = {k: v for k, v in after.items() if k != 'release_check'}
for name, run in (('before', before), ('after', after)):
    with tempfile.TemporaryDirectory() as tmp:
        def notes(*parts):
            f = Path(tmp, *parts)
            f.parent.mkdir(parents=True, exist_ok=True)
            return f
        c = SimpleNamespace(root=root, run=run, notes=notes)
        notes('outcome-release', 'V178.json').write_text(json.dumps({'at': V178, 'title': 'Release', 'landed': V178}))
        filed = []
        O.check_releases(c, now=V178 + O.RELEASE_WAIT + 1, add=lambda a: filed.append(a[1]) or 'B?')
        print(f'{name}: fix tasks filed for V178 (want []): {filed}')
