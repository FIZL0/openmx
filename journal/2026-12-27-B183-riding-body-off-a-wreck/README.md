# B183 — the riding body after a wreck put-back keeps the original's arm damping

After a put-back off a wreck, the riding body's arms sat up to 0.14 ft away from the original's. Now the put-back starts the body on the wreck's bones, so the first riding tick sets the damping the way the original does. The worst gap is now 0.018 ft. Found by R107.

## Why it drifted

- The original keeps one riding body through the wreck.
- Its riding entry sets each joint's critical damping from the bones' inertia. Through a wreck, those bones still carry the wreck's inertia.
- The game started a fresh riding body after the put-back. That body used the riding inertia, so the damping was wrong.

## Numbers

Test: `riding_spring`, run with `./kit display cargo test --release -p game-sim --test riding_spring the_riding_spring_follows -- --nocapture`. Settled worst gap is the arm difference after the riding body settles.

- Before, on main at e3422c5b4:
  - free06-down 3062: 0.1420 ft (frame 3076).
  - free09-down 2668: 0.1296 ft (frame 2682).
  - The test still passed, because its bound was 0.2 ft.
- After:
  - free06-down 3062: 0.0067 ft.
  - free09-down 2668: 0.0176 ft (frame 2676).
  - All entries: worst 0.0098 ft.
- Put-backs not off a wreck: unchanged.
- One number got worse. The worst entry turn on free09-down 2668 went from 0.0627 to 0.0833 (part 14, a hand, frame 2671). It is inside the 0.1 bound. The cause was not looked for.

## What changed

- `Riding::off_wreck` in `crates/game-sim/src/ragdoll_riding.rs`: makes an unplaced riding body on the wreck's bones. Its first tick then runs the riding entry.
- `Rider::take_thrown` in `crates/game-sim/src/rider.rs`: used by all four put-backs (the L1+R1 chord, the wreck clock, the wreck page, and the off-track reset through `put_back_on`). It works for the plain put-back and for the shell's cut one.
- A chord pressed during the wreck page's fade puts the bike back, then the page puts it back again (S84). That second put-back dropped the carried body. The original still holds its body then, with its riding entry to come. The game's body enters on the first put-back's tick already. In the plain put-back it takes no held ticks. That was so before B183 and is left as it is. So `Riding::off_wreck_again` gives its bones the wreck's inertia again. `Riding::waits_off_wreck` keeps a body that has not entered yet from being cleared.
- No wreck before the put-back, or no holds: nothing changes.
- The body is already in the snapshot and the hash. Replay seek and resync carry it. A test encodes, decodes, then runs 10 ticks, and the hashes match.
- Online: session riders have no riding body. `DrawnRiding` in `net/riding.rs` (the drawn riding ragdoll, picture only) keeps the bones of the last wreck it showed. It uses them only when the ghost's clock was wound up again since that wreck was last shown. So an earlier put-back's ghost cannot pass for this one. The test covers a taken-back wreck, with and without a ghost on. A wreck that a re-run took back leaves nothing behind.
- `riding_spring` bounds are tighter:
  - ENTRY_AT 0.06 to 0.02.
  - NEAR_AT 0.2 to 0.02.
  - NEAR_TURN 0.25 to 0.06.
- The C20 whip test keeps its old bounds, under the names WHIP_AT and WHIP_TURN, because its capture is not on this machine.
- With the carry swapped for a fresh body, all three test files fail.

## Tests

- `wreck_put_back`: 3 passed. It failed on main, with "Chord, cut false, tick 1: the put-back started a fresh riding body" (2 failed; those were the first two tests).
- `riding_spring`: 4 passed.
- `drawn_riding_wreck` in openmx: 1 passed.

## Tried and wrong

- First version: the body was carried only from `Rider::ragdoll_shown`. The clock and page put-backs fill that, but the chord and the off-track reset drop the bones first. So the most used put-back still started fresh.
- `riding_spring` could not show this, because it steps the body itself and not the game's `Rider`. The new headless ride test did.
- The test bike's file has no wreck limits. So the test turns wrecks off on the put-back's tick.
- For the second put-back of a chord-then-page, keeping only an unentered body worked for the cut put-back but not the plain one.

## Left alone

- A teleport out of a wreck (`Rider::teleported`, `Rider::place`) still starts a fresh body. The original has no teleport, so there is nothing to match.

## Not verified

- How it looks in the running game. The 4 cm arm difference was only measured in the test.
- The C20 whip check. Its capture, `context/c20/whip-right.txt`, is not on this machine.
- A live two-player session. Only `DrawnRiding` was run headless, with a session-style rider.
- The chord-then-page case against the original. There is no capture of the riding body there. It follows from the original's two held ticks.

## The wider suite

- All of `game-sim`, built before the chord-then-page fix: only `atv_ground`, `atv_search` and `atv_wheel` failed (6 tests). They read `context/capture/md37a/r46-race-*.csv`, which was re-recorded on this machine without its `wheel0.raw` columns. That is R46a's work, not this change; a note is on R46a.
- On the final code: the rider, wreck, ragdoll, replay and put-back tests of `game-sim`, and `online_riding`, `online_wreck_sound` and `drawn_riding_wreck` in `openmx`, pass.
