# 1 — atv voice table (PART)

Task R46. 2026-12-26. Partial. The rides are not re-recorded usably, so the replay question is open. Filed as follow-up R46a.

Goal: feed the ATV replay's between-frame sound code (`R44_CALLERS`) the original's voice status, so `RNG_LAG` can go.

## What I did

- Wrote `research/md37a/voice.toml`, a slim spec: pos, quat, the status, slots and state parts of the voice table, and rng.
- The voice table is `*(0x3dc5e0)+0x100`:
  - status shorts at +0x340 to +0x400;
  - generation at +0x1418, then flags and play position at +0x1478 to +0x1838;
  - state at +0x1840 to +0x1b40.
- `research/md37a/r46.py` drives `research/c28/record.sh`, which now takes a `SPEC=` env var. It compares `context/capture/md37a/r46-NAME.csv` with C28's `NAME.csv`.
- `research/md37a/r46-replay.patch` changes `replay.rs`. It lays the recorded table before each between-frame step. `R46_LAG` picks the row (default 1, the previous row).
  - It compiles (`cargo test -p game-sim --test atv_quad --no-run`).
  - It has never been run.

## What got in the way

- C28's states are PCSX2 2.9.127 saves. The system PCSX2 refuses them. The binary is in the shared context at `pcsx2-2.9.127`, and the copy needs its own kit config.
- A record field's max is `bytes:4096`. Adding 12 KB of extra fields to `atv.toml` made the recorder drop frames from row 166.
- Speed 1.0 gave 9% torn frames.
- Speed 0.12, slim spec: race-jump's pos and quat differed from C28 from row 3 on.
- Speed 0.04: they differed from row 52 on. There were 9 double-step rows, the first at row 61. C28 has none.
- Machine load average was about 250 to 380.

## Leftovers

- `r46-race-jump` csv and json in `context/capture/md37a`, and the tape `context/recordings/c28/r46-race-jump.p2m2`. Unusable take. A rerun overwrites them.
- A later run over the five wrecks was cut off when I stopped the emulator to wrap up. It left a 45-row `r46-race-jump-side` csv, and unused `r46-*` tapes. Also unusable.
- C28's own files are untouched.

## Not verified

- Whether real voice status makes the draws match. The patch has never run.
- Which row's table is right (`R46_LAG`).
- The other 14 rides are not re-recorded.
- Whether the value differences are real physics divergence or a row offset from dropped frames. Load is the likely cause. Not checked.
- The replays_by tests were not run for this task. No test code changed in the commit.
- The `record.sh` default path (`SPEC` unset) was not re-run.

## Next

R46a, the open replay question.
