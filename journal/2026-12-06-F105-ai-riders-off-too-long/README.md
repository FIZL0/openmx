# F105: AI race riders are put back on the track after OffTooLong

## What

- P403 put only humans back after 5 s off the track: `Sim::off_too_long` (crates/game-sim/src/lib.rs) skipped any rider with AI levers.
- The original's bike listener answers OffTooLong for every bike, and AI cards (`race::COMPUTER_CARD`, 0x0198_0c08) carry the off-track limit bit 0x100_0000, so they hear it.
- Removed the skip. An AI rider now goes through the same `Rider::put_back_on` at `Laps::way_back`. Its frame is marked respawned like a human's.
- Props are still put back only for a human (the existing `props_put_back_on` check).
- The AI brain needs no change: it reads its bike where the frame left it on its next think.

## Test

- New test `an_ai_rider_off_the_track_too_long_is_put_back_on_it` in crates/game-sim/tests/race.rs: sx01's race track on a flat floor, a human on the grid and an AI rider (spawn_ai) held 2000 ft off the track.
- Result: put back on tick 151 (5.03 s), its off-track clock at 5.000 s the tick before, set down 0.00 ft from the way back; the human never put back.
- With the old skip put back in, the test fails ("the AI rider was never put back").

## Not verified

- The shell (openmx binary) with real AI riders racing sx01 and leaving the track: not ridden, as the sim test covers the reset itself; the shell's race print already covers every player.
- sx01's own terrain under the test: the test rides a flat floor under sx01's track paths, since the reset reads only the cards, the paths and the ground height at the way back. Without MX.PSR the test skips (with a printed reason), as the other sx01 tests do.
- Whether the original's put-back placement for an AI bike matches the port's way back: the original's race placement was never traced (same as P403).

Next: none.
