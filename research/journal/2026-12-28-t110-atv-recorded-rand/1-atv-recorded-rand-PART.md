# 1 — the ATV replay on rand()'s recorded state

Task T110. 2026-12-28. Not finished: two s- wrecks regress (below).

## What I did

- `research/md37a/rand.py` records rand()'s state at each sim frame's start: a patched copy of the state files
  it in a ring, so late or missed rows lose nothing. All 15 rides are in `context/capture/md37a/rand-NAME.csv`.
- replay.rs lays that state before each frame. `RNG_LAG` and the `R44_CALLERS` code are gone.
- `r46.py` recorded s-steer with the wrong pad; C28 used `steer-early.pad`. Fixed there too.
- An s- row's own `rng` (r46) can be a few draws short of the next frame's start, so r46 takes disagreed.

## Results

- `./kit check -- -p game-sim --test atv_quad -- replays_by`: 30 passed. It does not assert s- ragdoll copies.
- race-jump (66), race-wheelie-launch (80), race-jump-side (183): wrecks and all ragdoll rows equal the capture.
- s-steer, s-steer-slow, s-jump-side, s-still, s-stoppie-short: the same ragdoll rows differ as before T110.
- **Regression:** s-jump differs from row 111 on and s-wheelie-launch from row 132 on. The fitted counts gave
  only rows 49 and 145. Both wreck spins (74, 82) are right.
- The takes are not at fault: their ragdoll copies equal C28's after those rows.
- On both rows the replay's frame makes one draw, the idle variant. From that frame's start to the next's the
  original makes 7 (s-jump 111) and 5 (s-wheelie-launch 132). On race-jump-side's 226 both make 1, and it passes.
- Guess, not checked: some of the original's extra draws (dust, R41) come before the idle draw in the frame.
- R46a's skipped check, the voice table (`R44_CALLERS=1 R46_LAG=1`) on all rides: the three race- wrecks fail
  from their wreck row on; the other 12 pass, s- ragdoll copies not asserted.

## Next

- Log rand()'s callers in order inside those two frames (R41's recipe), to see what draws before the idle pick.
- Then assert the s- ragdoll rows too, so this cannot pass silently.

## Not verified

- What draws before the idle variant on those two rows.
- No spec review, pitch or `done` yet.
