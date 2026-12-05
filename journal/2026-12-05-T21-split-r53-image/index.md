# T21 — split screen rides R53's own image

Split screen now runs R53's own image, not a stand-in. P1 flies the plane in seat 0. P2's wrecked bike sits in seat 1. The parked truck wakes on the same ticks as the lone Sim.

## Why

- S515 checked R53's shape only on a flat floor.
- r53_ride's helpers are private to game-sim's test crate, so split screen could not run the image itself.

## What changed

- `crates/openmx/src/main/split_contact_r53_tests.rs` (new): a `mod r53` with copies of the helpers r53_ride needs, cut to what the test reads.
  - The plane and truck come from the disc's machine.res, not MX.PSR.
- `crates/openmx/src/main/split_contact_tests.rs`: an `include!` at the end pulls the new file into `mod split_contact`.
- New test `split_contact::r53::split_screen_rides_r53s_image_with_the_truck_awake_on_a_lone_sims_ticks`.
  - Runs the lone Sim and the split world in step, on the capture's frame times (`capture/r53/wreck-truck.csv`).
  - Each world has its own copy of free09.
  - Ticks 348 to 384, which are rows 349 to 385.

## Result

- The truck is awake on rows 358, 359, 362, 374 to 378, 380, 381, 383, 384 and 385, in both worlds.
- The truck's place matches bit for bit on every row.
- The lone Sim also holds the anchors in `c16_fly.rs`: wakes on 358, asleep 364 to 373, wakes on 374.
- `cargo test -p openmx --bin openmx split_contact`: 23 passed.

## Checking the test can fail

- With split screen's plane lane made to never sleep a stepped car (a temporary change to `world_pass.rs`, reverted), the test fails on row 360.
- Dropping seat 1's bones after row 370 changed nothing in range. The bones touch the truck late on 385, which shows only on row 386.

## Dead end

- The first draft kept the parsed Terrain in a struct. It borrows its bytes, so that failed.
- Now the test parses the terrain once, and both worlds borrow it.

## Not verified

- Nothing. The shared context with the R53 state and capture is on this machine, so the test ran in full and did not skip.

## Next

- If `c16_fly.rs`'s helpers move to a shared test-support crate, this copy could use it.
