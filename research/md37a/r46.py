"""R46: re-record MD37a's rides with the sound driver's voice table and rand()'s state per row (voice.toml),
by C28's tape recorder, as context/capture/md37a/r46-NAME.csv (C28's own csvs stay). The ATV replay
(crates/game-sim/tests/atv_quad/replay.rs) reads the `rng` column.

    KIT_CONFIG=<SLUS-21104 kit.toml> KIT_PCSX2=N python3 research/md37a/r46.py PID [NAME ...]

PID is the running copy N's (started with QT_ACCESSIBILITY=1 QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1, on PCSX2
2.9.127, the states' version). With `compare` for PID nothing is recorded.

On a loaded machine a take misses frames or reads one late. The ride itself is the same every time, and so is
rand()'s state (T110), so a take's rows are folded into r46-NAME.csv by vsync: a row counts when its position
and attitude are C28's row's, and takes that both have a row must hold the same rand() state. Run it again
for the rides it says are missing rows. It is a script so that no command line names a state file.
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


def record(pid, name):
    """One take, as r46-NAME-take.csv."""
    kind, ride = name.split("-", 1)
    state = "air" if ride.startswith("jump") else "spawn"
    cmd = [ROOT / "kit", "pcsx2", "with", "--", "bash", ROOT / "research/c28/record.sh", pid, ATV,
           STATES / f"atv-{'r' if kind == 'race' else 's'}-{state}.p2s", f"r46-{name}-take", f"{ride}.pad"]
    env = {**os.environ, "SPEC": str(ROOT / "research/md37a/voice.toml")}
    return subprocess.run([str(c) for c in cmd], cwd=ROOT, env=env).returncode


def read(path):
    """A capture's rows by vsync."""
    csv.field_size_limit(1 << 24)
    if not path.exists():
        return {}
    with open(path) as f:
        return {row["vsync"]: row for row in csv.DictReader(f)}


def good(name, path):
    """The rows of `path` whose position and attitude are C28's on the same vsync, and C28's vsyncs."""
    c28 = read(CAPTURES / f"{name}.csv")
    rows = {v: r for v, r in read(path).items()
            if v in c28 and all(r[c] == c28[v][c] for c in r if c.startswith(("pos.", "quat.")))}
    return rows, list(c28)


def fold(name):
    """Fold the take into r46-NAME.csv (the rows already there stay) and drop the take."""
    out, take = CAPTURES / f"r46-{name}.csv", CAPTURES / f"r46-{name}-take.csv"
    (have, order), (new, _) = good(name, out), good(name, take)
    differ = [v for v in have if v in new and have[v]["rng"] != new[v]["rng"]]
    if differ:
        sys.exit(f"{name}: the take's rand() state differs from the rows on disk at vsyncs {differ}; kept {take}")
    rows = {**new, **have}
    if rows:
        with open(out, "w", newline="") as f:
            to = csv.DictWriter(f, next(iter(rows.values())).keys(), lineterminator="\n")
            to.writeheader()
            to.writerows(rows[v] for v in order if v in rows)
    take.unlink()
    os.replace(f"{take}.json", f"{out}.json")


def compare(name):
    rows, order = good(name, CAPTURES / f"r46-{name}.csv")
    missing = [i for i, v in enumerate(order) if v not in rows]
    return f"{name}: {len(rows)} of {len(order)} rows equal C28's" + (f", MISSING rows {missing}" if missing else "")


if __name__ == "__main__":
    pid, names = sys.argv[1], sys.argv[2:] or RIDES
    for name in names:
        if pid != "compare":
            if record(pid, name):
                print(f"{name}: record.sh failed", flush=True)
                continue
            fold(name)
        print(compare(name), flush=True)
