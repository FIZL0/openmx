# B98: roost off-centre on the dirt bike

result: the lean is the original's own. The port matches it. Waiting on a person to decide: keep it like the original, or centre it.
Next: if the person picks "centre", make the roost's sideways noise even about the tire in particles.rs (only for the bike's tire sprays) and flip the new test to check mean sideways speed ~0 and mean x within 0.03 ft.

## Findings
- Reproduced in tests/roost_offset.rs (free09, 250sx, 40 frames at 20 ft/s, side load 0):
  - 482 roost particles.
  - Mean sideways velocity +1.016 ft/s.
  - Mean 0.304 ft to the bike's right (+x) of the middle.
- Emitter place is fine.
  - Port: RearTire_Particle01 node at x -0.021 ft.
  - Original (P74 capture, kept as ORIGINAL in the test): x -0.001 ft.
  - Gap is 0.02 ft, too small to see.
- Sideways throw is not the cause.
  - Original straight full-gas capture (context/capture/s516/gas.csv, column r_side_per_load): rear side load is 0 or ±0.1–0.2, both signs.
  - Times SideForceScale 1.0 for the rear dirt spray, that is under 0.2 ft/s and not one-sided.
- Draw is not the cause. The test the_roost_is_drawn_off_the_blended_tire passes; the drawn point follows the particle.
- The cause is the noise in the disc's emitter file.
  - Rear Tire Dirt Spray .emt: MinimumVelocityNoise x -1, MaximumVelocityNoise x 3.
  - Front dirt spray is the same; its chunks are -1..1.
  - The node turns the noise, so it is in the bike's frame.
- The original does the same (read from its disassembly, not seen running).
  - The spray update sets the emitter's noise min/max x to the file's bounds, widened by |vx|/2 and the span.
  - Noise is min + span × r, with r from 0..1.
  - Either emit path has its mean at the bounds' middle: +1 ft/s.
  - The spray's setup attaches the emitter with "turn by node" on, so the original's noise is in the bike's frame too.

## What changed
- crates/openmx/tests/roost_offset.rs: new test a_straight_roost_leans_as_the_originals_file_says.
  - Node within 0.03 ft of the original's x.
  - Disc noise bounds are -1..3.
  - Mean sideways speed is the bounds' middle (±0.25).
  - Roost sits more than 0.1 ft to the side.
- No product code changed.

## Tried and dropped
- P74 capture (context/capture/p74/run.csv) is gone from this machine. The capture tests skip. The original's emitter point stays in the test as ORIGINAL.

## Not verified
- No picture of the original's roost riding straight. Its lean is read from code, not seen in PCSX2.
- No shot of the port's straight ride.
- The P74 capture checks (the_originals_roost_point_is_the_captures, the_bikes_emitters_follow_the_original) skipped.
- Whether "+x" is the rider's right or left on screen was not checked by eye.

## Decision needed
- DECIDE: keep the roost leaning as the original does, or centre it. Default if no answer: keep it as is.
