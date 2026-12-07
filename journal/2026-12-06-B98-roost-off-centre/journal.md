# B98: roost off-centre on the dirt bike

result: fixed. The bike's rear tire sprays are now centred on the tire riding straight (the person chose this over the original's lean).
Next: the front tire's dirt spray leans the same way (filed as a follow-up).

## Findings
- Reproduced on main's code first.
  - The new check a_straight_roost_stays_centred_behind_the_tire in crates/openmx/tests/roost_offset.rs failed.
  - 482 roost particles.
  - Mean sideways speed 1.016 ft/s.
  - 0.324 ft off the tire.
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
- The light dust plume is a second emitter on the same node.
  - It is "Rear Tire Dust Spray" (Generic kind, not a spray).
  - Its file is one-sided too: sideways place -0.5..0 ft, sideways noise 0..1 ft/s.
  - So the fix has to cover every emitter on the rear tire node, not only the dirt spray.

## What changed
- crates/openmx/src/particles.rs: when the bike's particle list is loaded, an entry on RearTire_Particle01 gets its sideways place and sideways noise centred on the tire.
  - Only bikes have that node.
  - Functions: on_the_bikes_rear_tire and centre_sideways.
  - Widths are kept.
  - The roost's noise -1..3 becomes -2..2.
  - The dust's place (file: 0 to -0.5) becomes 0.25..-0.25 and its noise -0.5..0.5.
  - The front tire is left as the original (not asked; spec review). Its dirt spray leans the same way: filed as a follow-up.
  - Chunks were already even and do not change.
- crates/openmx/tests/roost_offset.rs: check a_straight_roost_stays_centred_behind_the_tire (was a_straight_roost_leans_as_the_originals_file_says).
- Results after the fix:
  - Roost mean sideways 0.016 ft/s, 0.007 ft off the tire.
  - Light dust plume ("Rear Tire Dust Spray", 51 particles) 0.008 ft/s, 0.026 ft off the tire.
- tests/roost_offset.rs and tests/bike_particles.rs pass (4 + 4).

## Tried and dropped
- Centring only the spray's noise inside the spray update.
  - It fixed the roost's numbers.
  - The visible light plume stayed one-sided, because that plume is the other emitter.
- P74 capture (context/capture/p74/run.csv) is gone from this machine. The capture tests skip. The original's emitter point stays in the test as ORIGINAL.

## Shots
- free09, hand-written tape holding gas, debug build, headless.
- Top-down at frame 30, before and after: top-before-after.png (left before, right after).
- After, chase camera at frames 20, 30, 45: after-20-30-45.png.
- Before at frame 30: before-30.png.
- The plume has few, big puffs, so in one frame it can still lean by chance.
- A temporary build with one emitter skipped showed the plume is all from Rear Tire Dust Spray. It moves left or right with the random draw.
- From the top-down shot, with the camera looking along +z, the one-sided plume was on screen left.

## Not verified
- No picture of the original's roost riding straight. Its lean is read from code, not seen in PCSX2.
- The P74 capture checks (the_originals_roost_point_is_the_captures, the_bikes_emitters_follow_the_original) skipped.
