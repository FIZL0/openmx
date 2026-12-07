# B109: the shell's shared parked cars meet the knockable props

Split screen's shared parked cars (the shell's world pass) were framed with `Parked::frame`, so a
sleeping car's tire sort met no knockable props there. A lone seat's Sim frames them among its
props since B108 (`Parked::frame_among`).

## What I did

- Test first: `crates/openmx/src/main/parked_car_props_tests.rs` (a shell unit test, included from
  `main.rs` beside `split_contact_tests.rs`; an integration test under `crates/openmx/tests/` can't
  reach the shell's `World`, which lives in the binary). Two seats, free09's props in seat 0, seat 0
  holding free09's monster truck asleep. The truck's machine matrix is moved so one tire stands over
  a sleeping prop, trying props, tires and heights until game-sim's own `Parked::frame_among` wakes
  that prop. Then one pass of the shell's world.
- Before (main's code): `prop (0, 0) at Vf([1761.4493, 127.52311, 5192.7827, 1.0]); awake after the
  pass: []`, the test fails: "the shell's pass framed the sleeping truck among no props".
- Fix in `crates/openmx/src/main/world_pass.rs`:
  - the cars framed before every seat's bike now use `frame_among` with seat 0's prop set (still in
    seat 0's traffic at that point; `prop_seats::Shared::take` takes that same set later in the pass).
  - the no-plane frame inside `World::fly_held` uses `frame_among` with the shared set
    (`Shared::set_mut`).
- After: `awake after the pass: [(0, 0), (3, 0)]`, test passes. The 24 `split_contact` tests pass too.

## Not verified

- The no-plane frame in `World::fly_held` (two planes up but no plane met the cars) has no test of
  its own: building two flown planes that miss the cars is a heavy setup for a two-line change, and
  that branch is rare. It passes the same shared set the plane frame just above it uses.
- The lone plane and lone car lanes (cars stepped in a plane's or car's world) are untouched; the
  task named only the two frames above (B110 covers the plane's in-world listener).
- The test runs on a flat floor, not free09's ground, so the prop is stood over clear air; it skips
  without the disc.

Next: none.
