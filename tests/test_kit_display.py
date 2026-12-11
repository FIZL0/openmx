#!/usr/bin/env python3
"""Self-test for `./kit display` (ps2kit/platform_.py cmd_display), the runner's gate wrapper (T45).

    python3 tests/test_kit_display.py      (about five seconds; the private-display part needs weston + Xwayland)

What it holds the command to: the wrapped command's exit code comes back, its arguments pass through as they
are (with or without a leading `--`), it sees a private X display and no WAYLAND_DISPLAY when weston can start,
and when weston cannot start it still runs, with the env it had, and says why on stderr.
"""
from __future__ import annotations

import os
import shutil
import signal
import subprocess as sp
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
KIT = str(ROOT / 'kit')
SHOW = [sys.executable, '-c',
        'import os, sys; print(os.environ.get("DISPLAY", "-"), os.environ.get("WAYLAND_DISPLAY", "-"), *sys.argv[1:])']

ok = fail = 0


def check(cond, what: str) -> None:
    global ok, fail
    print(('  ok   ' if cond else '  FAIL ') + what)
    ok, fail = ok + bool(cond), fail + (not cond)


def kit(*args: str, env: dict | None = None) -> sp.CompletedProcess:
    return sp.run([sys.executable, KIT, 'display', *args], capture_output=True, text=True, timeout=60,
                  env=env or dict(os.environ))


def killed_leaves_nothing(env: dict, sig: int) -> bool:
    """Start `./kit display` on a long command, kill it with `sig` once its display is up, and say whether the
    display's X socket and its weston's Wayland socket are gone within ten seconds (T45: a `timeout` on the
    gate left both running)."""
    with tempfile.TemporaryDirectory() as d:
        said = Path(d) / 'display'
        p = sp.Popen([sys.executable, KIT, 'display', sys.executable, '-c',
                      f'import os, time; open({str(said)!r}, "w").write(os.environ["DISPLAY"]); time.sleep(120)'],
                     env=env, stdout=sp.DEVNULL, stderr=sp.DEVNULL)
        deadline = time.monotonic() + 30
        while not (said.exists() and said.read_text()) and time.monotonic() < deadline and p.poll() is None:
            time.sleep(0.1)
        if not said.exists():
            p.kill()
            p.wait()
            return False
        n = said.read_text()[1:]
        sock = Path(os.environ.get('XDG_RUNTIME_DIR', f'/run/user/{os.getuid()}')) / f'kit-display-{p.pid}'
        p.send_signal(sig)
        p.wait(30)
        deadline = time.monotonic() + 10
        while (Path(f'/tmp/.X11-unix/X{n}').exists() or sock.exists()) and time.monotonic() < deadline:
            time.sleep(0.1)
        return not Path(f'/tmp/.X11-unix/X{n}').exists() and not sock.exists()


def cost_counts_the_windows() -> None:
    """T49: the GPU memory line counts every process under the command that holds GPU memory (a test binary's
    shells), and the display's own servers apart. GPU memory itself is faked: no window here allocates any."""
    if not Path('/proc').is_dir():
        print('  skip GPU memory count: no /proc')
        return
    sys.path.insert(0, str(ROOT))
    from ps2kit import platform_ as pf
    held = {}
    real = pf.gpu_mib
    pf.gpu_mib = lambda pid, own=False: held.get(pid, 0.0)
    shell = sp.Popen(['sh', '-c', 'sleep 30 & sleep 30 & wait'])
    try:
        deadline = time.monotonic() + 10
        while len(pf.descendants(shell.pid)) < 2 and time.monotonic() < deadline:
            time.sleep(0.05)
        kids = pf.descendants(shell.pid)
        if len(kids) != 2:
            check(False, f'the GPU memory count finds the command\'s two processes (found {kids})')
            return
        server = sp.Popen(['sleep', '30'])
        held.update({kids[0]: 100.0, kids[-1]: 25.0, server.pid: 40.0})

        class Shown:
            procs = [server]
        cost = pf.DisplayCost(Shown())
        cost.root = shell.pid
        cost.sample()
        held.pop(kids[-1])
        cost.sample()
        check(len(kids) == 2 and cost.peak_windows == 125 and cost.peak_clients == 2 and cost.peak_server == 40
              and cost.peak_total == 165 and cost.samples == 2,
              f'the GPU memory line keeps the peaks of the windows and the display apart (got {cost.line()})')
        server.kill()
        server.wait()
    finally:
        pf.gpu_mib = real
        for k in pf.descendants(shell.pid):
            os.kill(k, signal.SIGKILL)
        shell.kill()
        shell.wait()


def main() -> int:
    r = kit(sys.executable, '-c', 'import sys; sys.exit(7)')
    check(r.returncode == 7, f'the command\'s exit code comes back (got {r.returncode}: {r.stderr.strip()[-200:]})')

    r = kit('--', *SHOW, '-p', 'openmx', '--', '--nocapture')
    check(r.returncode == 0 and r.stdout.split()[2:] == ['-p', 'openmx', '--', '--nocapture'],
          f'arguments pass through, a leading -- dropped (got {r.stdout.strip()!r})')

    r = kit('--size')
    check(r.returncode == 2 and 'kit display' in r.stderr, f'--size with no command prints usage (got {r.returncode})')

    r = kit('no-such-command-t45')
    check(r.returncode == 127 and 'command not found' in r.stderr, f'a missing command says so (got {r.returncode})')

    # weston off PATH: the command still runs, with the display env it had, and stderr says why
    with tempfile.TemporaryDirectory() as bare:
        env = {**os.environ, 'PATH': bare, 'DISPLAY': ':4242', 'WAYLAND_DISPLAY': 'outer-t45'}
        r = kit(*SHOW, env=env)
        check(r.returncode == 0 and r.stdout.split()[:2] == [':4242', 'outer-t45'],
              f'no weston: the command runs with the env it had (got {r.stdout.strip()!r})')
        check('no private display' in r.stderr, f'no weston: stderr says why (got {r.stderr.strip()!r})')

    if not (shutil.which('weston') and shutil.which('Xwayland')):
        print('  skip private display: weston or Xwayland is not installed')
    else:
        env = {k: v for k, v in os.environ.items() if k not in ('DISPLAY', 'WAYLAND_DISPLAY')}
        env['WAYLAND_DISPLAY'] = 'outer-t45'
        r = kit(*SHOW, env=env)
        disp, way = (r.stdout.split() + ['?', '?'])[:2]
        check(r.returncode == 0 and disp.startswith(':') and int(disp[1:]) >= 200 and way == '-',
              f'a private X display from :200 up, WAYLAND_DISPLAY dropped (got {r.stdout.strip()!r} '
              f'{r.stderr.strip()[-200:]!r})')
        check(not Path(f'/tmp/.X11-unix/X{disp[1:]}').exists() if disp.startswith(':') else False,
              'the private display ends with the command')
        check('./kit display: GPU memory peak' in r.stderr and 'display up in' in r.stderr,
              f'the run ends with its GPU memory line (got {r.stderr.strip()[-200:]!r})')
        for sig in (signal.SIGTERM, signal.SIGKILL):
            check(killed_leaves_nothing(env, sig), f'{sig.name} on ./kit display ends its weston and Xwayland too')

    cost_counts_the_windows()
    print(f'{ok} ok, {fail} failed')
    return 1 if fail else 0


if __name__ == '__main__':
    sys.exit(main())
