# 1 — the ATV replay on rand()'s recorded state

All 15 ATV rides now replay from the original's recorded rand() state by default. Every ride's ragdoll copies match the capture on every row.

Task T110. 2026-12-28.

## What I did

- `research/md37a/rand.py` replaces `r46.py` for this.
  - It plays each ride from a patched copy of its save state.
  - The game then files rand()'s state at each sim frame's start in a ring in its own memory.
  - Late or missed recorder rows lose nothing.
- All 15 rides are in `context/capture/md37a/rand-NAME.csv`.
- The replay lays that state before each frame.
- Gone: `RNG_LAG`'s fitted counts, the `R44_CALLERS` between-frame code, `r44-state.patch` and `r46-replay.patch`.
- s-steer now uses `steer-early.pad`, as C28 did. `r46.py` had used `steer.pad`.
- s-jump and s-wheelie-launch: after a wreck, the original's frame steps the dust before the idle-variant pick.
  - Each puff is two draws: 6 draws on s-jump 111, 4 on s-wheelie-launch 132.
  - The replay had no such puffs, so it picked the wrong idle variant.
  - `rand.py` now files the state at the pick for such frames.

## Results

- s-jump 111 and s-wheelie-launch 132 now pick the original's idle variant.
- All five wrecks equal the capture: race-jump 66, race-wheelie-launch 80, race-jump-side 183, s-jump 74, s-wheelie-launch 82.
- Every ride's ragdoll copies equal the capture on all rows.
- The s- rides' ragdoll copies are now asserted too. Before, the differences were only printed.
- Checked against the original's frames, and by the port with `./kit check -- -p game-sim --test atv_quad -- replays_by`.
- Old R46a check, the voice table (`R44_CALLERS=1 R46_LAG=1`, main's code):
  - The three race- wrecks fail from their wreck row on.
  - The other 12 passed, but their s- ragdoll copies were not asserted.
  - Those tables were missing rows for race-jump-side and six s- rides (all but s-still). Read that pass with care.

## Traps

- Run PCSX2 2.9.127 through a wrapper that sets `LD_LIBRARY_PATH`. Also set `QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1`.
- The game sometimes starts a frame one vsync count (2) late. So frames are matched by number, not by row position.
- Reading rand() beside an s- row (`r46.py`'s way) can be a few draws short.
- An s- row read during a copy can hold words of both frames. s-jump 50, s-jump-side 49, s-steer 81 and 87 each have 23 of 26
  words from their own frame. All four split at word 11, and the test accepts only one such split in a row.
- Captures are local, in the git-ignored `context/`. Without them the tests skip, so a skip is not a pass.

## Not verified

- The port does not make the between-frame draws or the wreck dust itself in this replay. They are taken from the recording.
- On the idle-variant frames the recorded state is worked out: the frame's start, stepped by the counted dust draws.
