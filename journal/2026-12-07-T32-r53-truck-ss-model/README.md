# T32: R53's lone-Sim truck off the split-screen model

Result: fixed. R53's c16_fly tests build the truck off monstertruck_ss.psg and check its inertia against the image.

## Done

- crates/game-sim/tests/c16_fly.rs, r53_ride_held: the truck's model is now `monstertruck\anim\monstertruck_ss.psg`. R53 is a two-player boot, and R69 found the original builds the split-screen truck off it.
- Both seat_truck calls for R53 (the first seat, and the one in the held loop) now check the Sim's inertia against the image instead of copying it off the image.
- Removed seat_truck's own_inertia parameter and its copy-off-the-image path. Nothing else used it.
- Removed the comment that said R53's inertia was taken off the image.
- Check: `cargo test --release -p game-sim --test c16_fly r53` gave 7 passed, 0 failed, 2 ignored. The two ignored are the beside-the-Sim printers, which were ignored before too.
- Ran one test with --nocapture. No skip line, so the disc and image were there.

Nothing tried failed.

## Not verified

- None.

Next: B106 moves the shell's split-screen truck to the same model.
