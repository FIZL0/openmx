# T82: `a_load_that_ends_hands_back_what_it_built_and_the_bar_fills` made robust

The test failed in T73's merge gate with "8 frames" and passed alone.

## What it raced

The wall clock. The build held at Ground for 100 ms, and the waiting side turned a frame per
1 ms sleep. The test asked for more than ten frames. On a busy gate a 1 ms sleep takes 10 ms or
more, so 100 ms gave 8 frames.

## The fix

`crates/openmx/tests/loading.rs`: the waiting side counts its frames in an atomic. After its
stages, the build waits until it has seen more than ten frames, before it ends. Now the frame
count is what the build waits on, not a time. A 60 s deadline stops a frozen waiting side from
hanging the test; then the frame-count assertion fails, as it should.

What the test checks is the same: the 100 ms hold is still timed (a slow machine only makes it
longer), the bar only fills, and the build's result comes back.

## Not verified

- I did not run it under the gate's real load: an `8 frames` run cannot happen any more, since
  the build cannot end before frame 11.
