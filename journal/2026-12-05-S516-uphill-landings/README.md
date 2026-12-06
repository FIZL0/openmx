# S516 — uphill landings keep the same speed as the original

The user said a landing on an uphill keeps too much momentum. In the port, the speed after touchdown matches the original's. No physics code changed.

## What was done

- Captured 8 uphill landings in PCSX2 on free09. The files are in `context/capture/s516/` (shared context): up25, up40, fast, gas, slam, steep, steepgas, steepfast.
  - Slopes were 13° and 27°. Speeds went up to 64 ft/s. One slam came down at g 28.
  - Pad idle in most. Gas held in the others.
- Found the slopes with the port's ground: x 4370 (rising 12 to 16°) and x 4260 (rising 25 to 30°).
- PCSX2 is now v2.9.192, so recording2's .p2s (v2.9.127) no longer loads. A fresh free09 image was booted with `research/r53/boot.py 3 1` (one player, no AI riders) into slot 3.
- Tools in `research/s516/`:
  - `tele.py` teleports the bike to the foot of a slope.
  - `land.sh` throws the bike, records the flight and landing, and writes the capture.
  - `ram.py` shows two RAM images side by side, with the differing words marked.
- New test `uphill_landings_keep_the_originals_speed` in `crates/game-sim/tests/replay.rs`.
  - It replays each landing with the captured pad.
  - It holds chassis speed to the original's within 0.5 ft/s, at 1, 3, 10, 20 and 30 ticks after touchdown.
  - All 8 pass.

## What was found

- Worst gap: 0.83 ft/s, on one tick of `fast`. There the port lands one tick early. Most cases agree to the printed digit.
- The first try rode race125p. The two gas cases split in the air. The boot image's engine curve is the Race 250's, not the Race 125's.
  - On race250p, all 8 match.
  - So the gap came from the test's bike, not the physics.
- The shell steps at 1/30 s, like the original (`crates/openmx/src/pace.rs`, TICK). Step size is not the cause.
- Copying recording2's state into a slot did not work, because the state is not compatible. The helper script was removed.

## What changed

- `crates/game-sim/tests/replay.rs`: the new test. It also uses `SaveState::open_booted` for boot images and `first_touchdown`.
- `research/s516/`: the four helper files above.
- `context/capture/s516/`: the 8 captures.
- `crates/game-sim/src/ride.rs`: unchanged.

## Not verified

- The feel in the shell. This needs a person to ride a step-up.
- Supercross step-ups. Only free09 slopes were captured.
- Bikes other than the Race 250 under throttle. The Race 125 was checked only with the pad idle.
- Gas that comes on only after touchdown, and landings with brake or lean held.
- The user's own settings and modifiers. None are on this machine. The tricks pack and the riding ragdoll in the shell could also make the shell differ from the sim.

## Next

- The user rides a step-up in the shell. Say which bike, track and settings were used, and whether it still feels wrong.
- If it still feels wrong, the cause is outside the landing rule. Possible causes: the settings or modifiers, another bike, another track's surface, or the original's own feel.
