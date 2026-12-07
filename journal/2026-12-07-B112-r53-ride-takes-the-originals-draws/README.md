# B112: R53's ride takes the original's draws; the Sim's bones strike the truck on 426

Result: fixed. The Sim's R53 ride now takes the original's rand draws, and P2's bones strike the parked truck on 426. The truck moves on 427, 429, 431 and 433, as in the capture.

## What was asked

- B112, follow-up of R76. The Sim's R53 ride lacked the original's rand draws, so P2's bones did not strike the parked truck on 426 or 427.
- Find the extra rand callers R76 could not place (rows 350 to 400). Have the ride draw them.
- Check: `cargo test -p game-sim --test c16_fly` passes with R53_PARTS past 427.

## Reproduced (before, on main's code)

- `r53_the_sim_parts_from_the_original_on_the_bounce` passed with R53_PARTS = 427. The Sim parts from the capture on 427.
- `r53_rows_beside_the_sim` (ignored test, run with --nocapture) on main:
  - Row 427: the capture's truck is awake, with truck_vel [0.0014169186, -0.02540075, -0.2695928].
  - The Sim's truck stays asleep. Its velocity does not change, at [-0.0015501406, -0.024909675, -0.26732573], on every row 424 to 433.
  - The capture moves the truck on 427, 429, 431 and 433.

## What was found

- Counted the capture's draws per row. Stepped the generator from each row's rng_state to the next. Compared with the whole-frame replay's rand calls, by return address. New ignored test: `r53_draws_beside_the_capture`.
- Every extra draw comes from the particle emitter at 0x150540. It draws two per particle, returning to 0x15070c and 0x150744.
- The emitter runs in the simulation from the same places (0x3d776c, 0x3d7c08, 0x13357c), with or without the render.
- The emitter only emits when its node was drawn the frame before:
  - At 0x1505c8 it compares the node's stamp (+0xb4) with the frame's stamp (lhu $gp-0x7f64).
  - The render's scene passes set that stamp.
  - The whole-frame replay runs no render. So P2's wreck bike's emitters emitted nothing.
- Extra draws per row:
  - Rows 351 to 354: 8 each.
  - Rows 355 to 357: 4 each.
  - Row 381: 12 (380 plus 381).
  - Rows 385 and 386: 6 together.
- Rows with 0 capture draws followed by a double row (358, 361/362, 374, 380) are late reads of rng_state. They are not missing draws.
- Running the render after each frame makes the replay's generator equal the capture's on every row 350 to 442. No generator is put back. The exceptions are the 5 late-read rows.
  - The render is set up as `tests/ai/draws.rs`'s `render_setup` does it: hardware registers as storage, kernel calls return 0, and the three waits are stubbed.
  - The app's render runs in slot 0x38 (app_render).
  - The rider animation pick (rand at 0x249098) draws on row 401.
- With that original frame beside the ride:
  - The Sim's bones, posed on its rests, strike the truck late on 426.
  - The truck moves on 427, 429, 431 and 433. Its velocity matches the capture bit for bit.
  - The Sim matches the capture on every row to 442. P2 gets up after tick 442 in the Sim. The capture's p2_reason is 0 from row 444.
- P2's bones stay within 5e-6 ft of the original's on every row 350 to 442. Before, the gap was 0.0055 ft by row 410 and 0.07 ft by row 433.

## What failed or was tried

- First try: the whole frame without render, with the generator put back from the capture at row 401 (R76's trick). It also fixed 427 to 433. But it used the capture's generator. Replaced by the drawn frame, which needs nothing from the capture.
- Running the render bare first panicked on `interrupts_off` (mfc0 Status at 0x404d20). Then it panicked on DMA status 0x1000e010 at 0x177e50. `tests/ai/draws.rs`'s `render_setup` fixed both.
- Searching the parts row out to the capture's end (497) panicked. P2 is up after tick 442, so the search stops at R53_LAST = 442.

## What changed

- `crates/game-sim/tests/c16_fly/r53_frame.rs`: new `drawn_frame` (the whole frame, then the render) and `render_setup`. `through` is now pub.
- `crates/game-sim/tests/c16_fly.rs`:
  - `r53_ride_held`'s original runs `drawn_frame` instead of the node update alone.
  - New const R53_LAST = 442. R53_PARTS = R53_LAST + 1, because there is no parting while P2 is down.
  - The parts test searches to R53_LAST. It asserts the bones wake the truck late on 426, and the truck's velocity matches bit for bit on 427, 429, 431 and 433.
  - New test `r53_the_drawn_frame_draws_as_the_capture`. The generator equals the capture's on every row except R53_LATE_DRAWS = [358, 361, 362, 374, 380], each a late read. Without the render, row 351 is off. The pick draws on 401.
  - New ignored diagnostic `r53_draws_beside_the_capture`. It reads the env vars R53_DRAWS_SEEDED, R53_DRAWS_UNDRAWN and R53_DRAWS_EMITTERS.
  - Docs of R53_HELD and of R76's test are updated.
- `crates/game-sim/src/ragdoll_scene.rs`: not changed. The Sim's ragdoll draws rand only at wreck entry. The ride takes its rests from the original beside it. The Sim has no particle emitter, so no Sim code needed the emitter's rand.
- `cargo test -p game-sim --test c16_fly`: 25 passed, 9 ignored (about 19 s).

## Not verified

- That the Sim on its own (outside this test, e.g. the shell's Body::ragdoll_posed) picks the same rider animation as the original on row 401. The ride's rests come from the original replay, not from the Sim's animation.
- Why the Sim's P2 gets up a row before the capture reads it (Sim after tick 442, capture p2_reason 0 on 444). It may be a late read. Not checked.
- The render's own draws (e.g. tyre track rows, S328d) were not separated out. None appeared in this replay's rand calls.

Next: port the emitters' visibility gate only if a Sim feature ever needs the original's generator through a render-gated emitter. Otherwise, none.
