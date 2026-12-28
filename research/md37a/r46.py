"""R46: re-record MD37a's rides with the sound driver's voice table per row (voice.toml), by C28's tape
recorder, as context/capture/md37a/r46-NAME.csv (C28's own csvs stay), and say how far each new ride is
from C28's.

    KIT_CONFIG=<SLUS-21104 kit.toml> KIT_PCSX2=N python3 research/md37a/r46.py PID [NAME ...]

PID is the running copy N's (started with QT_ACCESSIBILITY=1, on PCSX2 2.9.127, the states' version).
With `compare` for PID nothing is recorded. It is a script so that no command line names a state file.
"""
import csv
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
STATES = ROOT / "context/mxvatv-ps2/md37a"
CAPTURES = ROOT / "context/capture/md37a"
ATV = "0x150a990"
RIDES = [
    f"{kind}-{ride}"
    for kind in ("race", "s")
    for ride in ("steer", "steer-slow", "stoppie-short", "wheelie-launch", "still", "jump", "jump-side")
] + ["race-probe"]
PADS = {"s-steer": "steer-early"}  # C28's s-steer; every other ride's pad has the ride's name


def record(pid, name):
    kind, ride = name.split("-", 1)
    state = "air" if ride.startswith("jump") else "spawn"
    cmd = [ROOT / "kit", "pcsx2", "with", "--", "bash", ROOT / "research/c28/record.sh", pid, ATV,
           STATES / f"atv-{'r' if kind == 'race' else 's'}-{state}.p2s", f"r46-{name}", f"{PADS.get(name, ride)}.pad"]
    env = {**os.environ, "SPEC": str(ROOT / "research/md37a/voice.toml")}
    return subprocess.run([str(c) for c in cmd], cwd=ROOT, env=env).returncode


def compare(name):
    new = CAPTURES / f"r46-{name}.csv"
    if not new.exists():
        return f"{name}: not recorded"
    csv.field_size_limit(1 << 24)
    with open(CAPTURES / f"{name}.csv") as a, open(new) as b:
        old, got = list(csv.DictReader(a)), list(csv.DictReader(b))
    columns = [c for c in old[0] if c in got[0] and c not in ("vsync", "frame", "t")]
    off = {}
    for i, (x, y) in enumerate(zip(old, got)):
        for c in columns:
            if x[c] != y[c]:
                off.setdefault(c, []).append(i)
    say = ", ".join(f"{c} {len(r)} rows from {r[0]}" for c, r in off.items()) or "every column equal"
    short = "SHORT TAKE, " if len(got) != len(old) else ""
    return f"{name}: {short}{len(got)} rows (C28 {len(old)}), {say}"


if __name__ == "__main__":
    pid, names = sys.argv[1], sys.argv[2:] or RIDES
    for name in names:
        if pid != "compare" and record(pid, name):
            # Any csv on disk is an earlier take's.
            print(f"{name}: record.sh failed", flush=True)
            continue
        print(compare(name), flush=True)
