# F113: front tire dirt spray centred on the tire

result: fixed. Riding straight, the dirt bike's front tire dirt spray no longer leans to one side.
Next: none.

## What changed
- crates/openmx/src/particles.rs: the B98 centring now covers both bike tire nodes.
  - The node check is `on_a_bike_tire`: `RearTire_Particle01` or `FrontTire_Particle01`.
  - The front dirt spray's sideways noise -1..3 ft/s becomes -2..2 (width kept).
  - The front chunks' noise is already even (-1..1), so it does not change.
- crates/openmx/tests/front_roost_centred.rs: new check `a_straight_front_spray_stays_centred_on_the_tire`.
  - free09, 250sx, front node from the posed chassis, 40 frames straight at 20 ft/s, both tires down and spinning on dirt.
  - Asserts the file's noise is -2..2, the chunks' stays even, mean sideways speed under 0.25 ft/s and mean x within 0.05 ft of the node.

## Results
- Without the front node in the check (temporary edit), the new test fails: the front spray's noise is the file's, not -2..2.
- With the fix: 479 front dirt spray particles, mean sideways 0.023 ft/s, 0.017 ft off the tire.
- tests/roost_offset.rs (rear still 0.016 ft/s, 0.007 ft), sim_dust.rs and bike_particles.rs pass.
- roost_offset's P74 capture check skips: the capture is not on this machine (as in B98).

## Not verified
- No picture of the front spray in the game; the check is numbers only.
