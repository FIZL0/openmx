# T25: the_carried_velocity_is_the_originals fails in a merge checkout

The test did not fail under load. It failed because it was in a checkout with no kit.toml.

- In T21's merge gate (`.runner/gates/1eef4d21…-051980d85ff7.failed`), the panic was at
  `two_p_truck.rs:373`: `addr("wheel_contact_velocity").unwrap()` returned
  "no kit.toml in /home/rycs/runs/openmx/merge2 yet".
- The test looked up the game's address before it loaded the first S159 image. Loading the image
  is what checks for kit.toml and the game data, and skips the test when they are missing. So with
  no kit.toml, the test panicked before it could skip. The other tests in the file load the image
  first, so they skipped cleanly.
- Alone in a slot (which has kit.toml) the lookup works and the image check skips. That is why it
  "passed alone".
- Fix: look the address up inside the loop, after `image(frame)` has returned an image. Nothing
  else changed.

Checked:
- `cargo test -p game-sim --test two_p_truck` in this worktree: 8 pass, 1 ignored. The test skips
  because the S159 images are missing.
- The same run with `KIT_ROOT` set to an empty folder (like the merge checkout): it prints
  `SKIPPED: no kit.toml …` and passes. Before the fix, it would panic at line 373.

**Not verified**
- The test's real comparison, with the S159 RAM images: `context/states/s159/` is not on this
  machine, in the slot or in the shared `~/repos/openmx/context`. So the lookup's new place was
  only run on the skip path. The lookup is the same call, just made later, so the result should
  not change.

Next: none.
