# 1 — re-record and the voice table

Task R46a. 2026-12-27.

## What I did

- Re-recorded md37a rides with the voice table (`research/md37a/r46.py`, PCSX2 2.9.127, speed 0.12):
  - race-jump, race-steer-slow, race-stoppie-short: all 300 rows equal C28's.
  - race-steer: one row differs (row 59, position and quaternion). Record it again.
  - The other eleven failed or were not run: I stopped PCSX2 while the batch was still going, to end the
    session.
- Applied `r46-replay.patch` for measurement only and ran race-jump with `R44_CALLERS=1` at `R46_LAG`
  0, 1 and 2. All fail: the ragdoll copies differ from the wreck row, 66, on.

## Why the voice table is not enough

- Original rows 52–56 draw 4 each (the frame's own dust emitters). The replay also draws the no-repeat
  sound pick and the engine note on each of those rows.
- At lag 1 the replay allocates its sound a row late, so the laid table already holds the original's voice
  in slot 0.7. It takes slot 0.8, which the next lay wipes, so it starts the sound again every frame.
- At lag 2 the replay holds another voice in 0.7 (flags 0x62, not in the recorded rows) and again takes 0.8.
- The table is read once a row and the driver changes it mid-frame. I found no single lag that fits.
- R44's journal has the route that does work: lay rand()'s state.

## Traps

- `context/pcsx2-2.9.127/usr/bin/pcsx2-qt` starts the system PCSX2 (2.9.192), which refuses these states,
  and the recorder then waits out its whole timeout. Use a wrapper around
  `context/pcsx2-2.9.127/opt/pcsx2/usr/bin/pcsx2-qt` that sets `LD_LIBRARY_PATH` and `QT_PLUGIN_PATH` to
  that folder's `lib` and `plugins`, and name it as `pcsx2` in a copy of `context/c32-atv-kit.toml`.

## Not verified

- Four of the five wrecks' spins and the s- idle variants with the voice table: no re-record for them.
- race-jump's replay with `R44_CALLERS` is the only one run. race-steer-slow and race-stoppie-short have
  clean re-records and were not tried.
- R46a's check (`replays_by` on the unchanged code) is left to the gate: no code changed.
