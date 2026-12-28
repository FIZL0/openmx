# R107: wreck inertia after a riding put-back

## Answer

- After a wreck put-back, the port's riding body drifts from the original.
- Worst gap: 0.142 ft at free06-down frame 3076, and 0.130 ft at free09-down frame 2682.
- Cause: the original keeps one body through a wreck. The port starts a fresh one.
- Seeding the wreck's bone inertia cuts the gap to about 0.02 ft.
- Carrying the whole body across the wreck gets it under 0.02 ft.

## Measured

- Test: `crates/game-sim/tests/riding_spring.rs`, clean captures in `context/s74`.
- Run:
  `./kit display cargo test --release -q -p game-sim --test riding_spring the_riding_spring_follows -- --nocapture`

## Cause

- `Ragdoll::ride_enter` in `crates/game-sim/src/ragdoll.rs` sets the joints before the bones.
- So each joint's critical damping uses the bones' inertia left by the wreck (`wreck_inertia`).
- The original does this because it keeps one body through the wreck.
- The test starts a fresh `Riding::new` body, which has the riding inertia.

## The game does the same

- `rider.rs` drops `Rider::riding` at the wreck entry (`enter_late`).
- `riding_tick` sets it to None while the rider is down.
- A fresh one is made after the put-back.
- `openmx/src/net/riding.rs` does likewise.
- Players should see this on arm parts after any put-back off a wreck, until the next riding entry.
- This is read from the code. It was not measured in the running game.
- The wrong damping stays until the next riding entry. The big gap is only the first 15 ticks or so, when the body is still settling; once still, the damping has little to act on (reasoned, not measured).

## Experiment 1: seed the inertia (temporary, reverted)

- Change: in `ride_watched`, when `rows[from-1].mode()==2`, set each bone's inertia to its `wreck_inertia` on `riding.actor.ragdoll`.
- Settled worst:
  - free06-down 3062: 0.1420 to 0.0201 ft.
  - free09-down 2668: 0.1296 to 0.0200 ft.
  - free06-downchord 3020 (chord taken in a wreck): 0.0139 to 0.0068 ft.
- Entry worst over all cases: 0.0425 to 0.0208 ft.
- Put-backs not off a wreck are unchanged.

## Experiment 2: carry one body (temporary, reverted)

- Change: one body carried from 20 ticks before the wreck, through the wreck ticks (mode 2), into the put-back.
- Settled:
  - free06-down 0.0067 ft.
  - free09-down 0.0176 ft.
  - downchord 0.0068 ft.
- Settled turn on free09-down: 0.0449 (bound 0.25).

## Open

- Inertia alone leaves 0.0201 and 0.0200 ft. Carrying the body gets under 0.02 ft.
- What makes that last bit is not isolated.
- Guess, not tested: other wreck leftovers, such as the pins' sticky limit flags.

## Not verified

- The difference was not checked in the running game or in netplay.
- The cause of the last 0.02 ft under inertia-only seeding is not known.
- No run against the original beyond the existing s74 captures.

## Status

- Research only. No product code or test was changed.
- So `riding_spring` as committed still prints 0.142 and 0.130 ft. The Check's "under 0.02 ft" needs the fix.
- The fix is filed as B183.
