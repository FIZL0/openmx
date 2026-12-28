"""T110: record rand()'s state at the start of every sim frame of MD37a's rides, as
context/capture/md37a/rand-NAME.csv (vsync, rng: one row for each row of C28's NAME.csv, the state the frame
after that row started from; when that frame picks the rider's idle variant, the state it picked it from). The ATV
replay (crates/game-sim/tests/atv_quad/replay.rs) lays it.

    KIT_CONFIG=<SLUS-21104 kit.toml> KIT_PCSX2=N python3 research/md37a/rand.py PID [NAME ...]

PID is the running copy N's, or `fold` to fold takes already there (started with QT_ACCESSIBILITY=1 QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1, on PCSX2
2.9.127, the states' version). It is a script so that no command line names a state file.

The recorder reads the s- rides while the between-frame sound code is still drawing, so rand()'s state read
beside a row is not the next frame's. Here the game keeps it: a copy of the ride's state has the sim frame's
first two instructions moved to a trampoline that first stores the frame's vsync and rand()'s state in
a ring. A row holds the last 128 frames, so rows the recorder misses cost nothing.

After a wreck the frame steps the trail's dust, two draws a puff, before the rider's update. The replay has none of
those puffs, and the one draw it does make there is the idle variant's pick. So rand() itself has a trampoline
too: it counts the frame's draws and files the count at the pick, which gives the state the pick was made from.
"""
import csv
import os
import struct
import subprocess
import sys
import tempfile
import zipfile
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

SIM_FRAME, RING, CODE = 0x204040, 0x000F0000, 0x000F1000
VSYNC, RAND_STATE = 0x3FA6D8, 0x393848
FRAME_HEAD = (0x27BDFFB0, 0x3C02003F)  # addiu sp, sp, -0x50; lui v0, 0x3f
RAND, RAND_CODE, IDLE_PICK = 0x3561A8, 0x000F1080, 0x4EB54C  # rand(), its trampoline, the idle pick's call of it
RAND_HEAD = (0x27BDFFF0, 0x3C020039)  # addiu sp, sp, -0x10; lui v0, 0x39


def split(at):
    """`at` as a lui's half and the signed offset's."""
    return (at + 0x8000) >> 16, at & 0xFFFF


def trampoline():
    (vhi, vlo), (rhi, rlo) = split(VSYNC), split(RAND_STATE)
    return [
        0x3C0C0000 | RING >> 16,  # lui t4, ring
        0x8D8D0000,               # lw t5, 0(t4)          frames so far
        0x31AE007F,               # andi t6, t5, 127
        0x000E7100,               # sll t6, t6, 4
        0x01CC7021,               # addu t6, t6, t4
        0x25AD0001,               # addiu t5, t5, 1
        0xAD8D0000,               # sw t5, 0(t4)
        0x3C0F0000 | vhi,         # lui t7, vsync
        0x8DEF0000 | vlo,         # lw t7, vsync(t7)
        0xADCF0010,               # sw t7, 0x10(t6)
        0x3C0F0000 | rhi,         # lui t7, rand state
        0xDDEF0000 | rlo,         # ld t7, state(t7)
        0xFDCF0018,               # sd t7, 0x18(t6)
        0xADC00014,               # sw zero, 0x14(t6)     no idle pick yet
        0xAD800004,               # sw zero, 4(t4)        no draws yet
        0xAD8E0008,               # sw t6, 8(t4)          this frame's entry
        FRAME_HEAD[0],
        0x08000000 | (SIM_FRAME + 8) >> 2,  # j the frame's third instruction
        FRAME_HEAD[1],
    ]


def rand_trampoline():
    back = IDLE_PICK + 8
    return [
        0x3C0C0000 | RING >> 16,  # lui t4, ring
        0x8D8D0004,               # lw t5, 4(t4)          the frame's draws
        0x25AD0001,               # addiu t5, t5, 1
        0xAD8D0004,               # sw t5, 4(t4)
        0x3C0F0000 | back >> 16,  # lui t7, the pick's return
        0x35EF0000 | back & 0xFFFF,  # ori t7, t7, ...
        0x17EF0002,               # bne ra, t7, past the store
        0x8D8E0008,               # lw t6, 8(t4)
        0xADCD0014,               # sw t5, 0x14(t6)       which draw of the frame the pick is
        RAND_HEAD[0],
        0x08000000 | (RAND + 8) >> 2,  # j rand()'s third instruction
        RAND_HEAD[1],
    ]


def step(state, draws):
    """rand()'s state that many draws on (newlib's LCG)."""
    for _ in range(draws):
        state = (state * 0x5851F42D4C957F2D + 1) & 0xFFFFFFFFFFFFFFFF
    return state


def patch(state, out):
    """A copy of the save state whose sim frame and rand() keep the ring."""
    with zipfile.ZipFile(state) as a, zipfile.ZipFile(out, "w") as b:
        for part in a.infolist():
            data = a.read(part.filename)
            if part.filename == "eeMemory.bin":
                ram = bytearray(data)
                assert struct.unpack_from("<2I", ram, SIM_FRAME) == FRAME_HEAD, "the sim frame's first words"
                assert struct.unpack_from("<I", ram, 0x393A90)[0] + 0xA8 == RAND_STATE, "rand()'s state"
                assert not any(ram[RING:CODE + 0x100]), "the ring's memory is in use"
                code = trampoline()
                struct.pack_into(f"<{len(code)}I", ram, CODE, *code)
                struct.pack_into("<2I", ram, SIM_FRAME, 0x08000000 | CODE >> 2, 0)
                assert struct.unpack_from("<2I", ram, RAND) == RAND_HEAD, "rand()'s first words"
                code = rand_trampoline()
                struct.pack_into(f"<{len(code)}I", ram, RAND_CODE, *code)
                struct.pack_into("<2I", ram, RAND, 0x08000000 | RAND_CODE >> 2, 0)
                data = bytes(ram)
            b.writestr(part.filename, data, compress_type=part.compress_type)


def record(pid, name, work):
    """One take, as rand-NAME-take.csv."""
    kind, ride = name.split("-", 1)
    state = Path(work) / "patched.p2s"
    patch(STATES / f"atv-{'r' if kind == 'race' else 's'}-{'air' if ride.startswith('jump') else 'spawn'}.p2s", state)
    cmd = [ROOT / "kit", "pcsx2", "with", "--", "bash", ROOT / "research/c28/record.sh", pid, ATV, state,
           f"rand-{name}-take", f"{PADS.get(name, ride)}.pad", "310"]
    env = {**os.environ, "SPEC": str(ROOT / "research/md37a/rand.toml")}
    return subprocess.run([str(c) for c in cmd], cwd=ROOT, env=env).returncode


def read(path):
    csv.field_size_limit(1 << 24)
    with open(path) as f:
        return list(csv.DictReader(f))


def frames(take):
    """Every frame's state, or its idle pick's, off the rows' rings, by the vsync it is due at: two a frame from the first's (now
    and then the game starts one a vsync count late)."""
    out = {}
    for row in take:
        ring = bytes.fromhex(row["ring"])
        count = struct.unpack_from("<I", ring)[0]
        for k in range(max(0, count - 127), count):
            vsync, pick, state = struct.unpack_from("<IIQ", ring, 0x10 + 16 * (k % 128))
            out[k] = (vsync, step(state, max(0, pick - 1)))
    first = out[0][0]
    late = [k for k, (vsync, _) in out.items() if vsync - first - 2 * k not in (0, 2)]
    assert not late, f"frames {late[:9]} are not two vsyncs apart"
    return {first + 2 * k: state for k, (_, state) in out.items()}


def fold(name):
    """rand-NAME.csv from the take, which is C28's ride if its rows are; the take is deleted."""
    take, c28 = read(CAPTURES / f"rand-{name}-take.csv"), read(CAPTURES / f"{name}.csv")
    states = frames(take)
    rows = {row["vsync"]: row for row in c28}
    words = [k for k in take[0] if k.startswith(("pos", "quat"))]
    met = [row for row in take if row["vsync"] in rows]
    off = [row["vsync"] for row in met if any(row[k] != rows[row["vsync"]][k] for k in words)]
    quad = [bytes.fromhex(row["obj0"] + row["obj1"]) for row in c28]
    at = {row["vsync"]: i for i, row in enumerate(c28)}
    copies = [at[row["vsync"]] for row in met
              if bytes.fromhex(row["spin"] + row["bones"]) != (q := quad[at[row["vsync"]]])[0x870:0x890] + q[0x930:0x978]]
    print(f"{name}: rows whose ragdoll copies are not C28's: {copies}", flush=True)
    lost = [i for i, v in enumerate(rows) if int(v) not in states]
    print(f"{name}: {len(met)} of {len(c28)} rows met, {len(off)} not C28's (vsyncs {off[:12]}), frames lost after rows {lost}", flush=True)
    if lost or not met or len(off) > len(met) // 10:
        print(f"{name}: NOT folded; the take is kept", flush=True)
        return
    with open(CAPTURES / f"rand-{name}.csv", "w", newline="") as f:
        out = csv.writer(f, lineterminator="\n")
        out.writerow(["vsync", "rng"])
        out.writerows([v, struct.pack("<Q", states[int(v)]).hex()] for v in rows)
    for end in ("csv", "csv.json"):
        (CAPTURES / f"rand-{name}-take.{end}").unlink()


if __name__ == "__main__":
    pid, names = sys.argv[1], sys.argv[2:] or RIDES
    for name in names:
        if pid != "fold":
            with tempfile.TemporaryDirectory() as work:
                if record(pid, name, work):
                    print(f"{name}: record.sh failed", flush=True)
                    continue
        fold(name)
