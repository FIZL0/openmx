# B145: the joins-build cancel test misses a short pass

## What was wrong

`back_while_a_worlds_joins_build_returns_to_the_pick_promptly` (tests/loading.rs) presses Back
through the `OPENMX_LOAD_CANCEL=5:Joining the maps, pass` hook. The hook looks at the line under the
bar once per drawn frame. world_mxu_free's joins now build in one short pass (planned in 0.1 s here),
so when a frame is slow (a busy gate, software drawing) the whole pass can come and go between two
looks. Then no cancel fires, the ride runs, and the test finds no "loading: cancelled at" line.

## Reproduced

- The test alone passes here, even pinned to one core with three CPU hogs (3/3), so the gate's red
  did not show by itself.
- Same mechanism, made certain: aim the hook at one solving step, `5:Joining the maps, pass 1 17 of`.
  On main's binary: 3/3 runs missed it and rode (`ride hash 0x984779cce477e50a`, no cancel line).
- After the fix: 3/3 `loading: cancelled at Joining the maps, pass 1 17 of 33`, stopped in 0.1 s.
- New test `a_cancel_aimed_at_one_step_of_a_worlds_joins_is_caught` keeps that check.

## Fix (src/loading.rs)

- A CANCEL or CLOSE hook with a `<line>` now makes the build wait at the first step whose line
  starts with it, until the hook has pressed (up to 10 s, once). No hook set: nothing changes.
- First try waited on one thread only: the joins solve on several threads, the others kept moving
  the count, the line never matched and the ride ran after 10 s. Now the line is kept under the bar
  while waiting, and the build's other threads wait too.
- `cargo test -p openmx --test loading`: 85 passed.

## Not verified

- The gate's own red was not seen here: the original test passes on this machine, alone and under
  load. The fix is shown by the aimed-step check above, the same race made certain.
- "original_mode ran with no display" from the brief: not looked at; this run also says
  "renderer: no GPU window" and draws in software, and the loading tests pass that way.
