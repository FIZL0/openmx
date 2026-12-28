# 1 — the ATV replay's rand() lag from the recorded state

Task R44 (with R46a). 2026-12-27.

## What I did

- Tried the task's route: the original's own between-frame callers (`R44_CALLERS`) with the recorded sound
  voice table laid (`research/md37a/r46-replay.patch`, applied only for the run). Journal:
  research/journal/2026-12-27-r46a-atv-voice-table.
- It does not reproduce race-jump's draws at `R46_LAG` 0, 1 or 2.
- Tried laying rand()'s state itself, from the re-record's `rng` column, before each frame.
  `research/md37a/r44-state.patch` adds it as `R44_STATE=1` (the row before the frame).
- With `R44_STATE=1`, `race_jump_replays_by_the_originals_frame` passes, ragdoll copies included. It needs
  no fitted count for this ride. `RNG_LAG`'s rows are still applied in that run, then overwritten.
- So, for race-jump, the lag can come from measured state, with no sound or effects code to model. Landing
  it is T110.
- This drops the task's route (the original's callers) rather than finishing it. Laying the state before
  every frame does not show that the replay draws rand() as the original between frames.

## How it was proved

- `./kit check -- -p game-sim --test atv_quad race_jump_replays_by_the_originals_frame` with `R44_STATE=1`:
  1 passed, on the r46 race-jump re-record (all 300 rows equal C28's).

## Not verified

- The other four wrecks, the s- idle variants and the other ten rides: their r46 captures were not all
  recorded, and only race-jump was run. T110.
- No code changed (research task).
