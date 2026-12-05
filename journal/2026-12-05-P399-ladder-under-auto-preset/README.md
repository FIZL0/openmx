# P399: the GPU-timed render scale ladder runs under the Auto preset

Next: ride world_ultra on the iPhone 15 Pro and look for 'render scale: … (auto)' in the slow stretches.

## What I did

- Ported the parked work (wip/P399, wip/P399-2) onto main. Both earlier merges failed only because
  the merge worktree lacked kit.toml (game-sim air/ai tests), not because of this change.
- main.rs was split since (C48): the ride loop now lives in `crates/openmx/src/main/ride.rs`, so the
  main.rs part of the change went there instead.
- `AutoScale` (game-render `gpu/scale.rs`) gets a top: `under(top)` sets the scale it climbs back to
  (whole for an Auto scale, the preset's scale under the Auto preset); `stop()` makes the next run
  start over from the top.
- The ride loop runs the ladder when the scale is Auto, or when the Auto preset fixed a scale and its
  tuning is through for the ride (and the scale was not picked on the command line). Otherwise the
  ladder stops and the fixed scale is put back, printing 'render scale: … (settings)'.
- Test: `the_ladder_steps_down_from_the_presets_scale_and_back_to_it` replays the phone's throttled
  case (33 ms at 75%, 60 Hz budget): down to half, back up to 75% and no further.

## Tried and failed

- none (the earlier merge failures were the merge worktree, see above).

## Not verified

- The world_ultra ride on the iPhone 15 Pro: needs the phone in hand for a long ride until it
  throttles; not something this machine can drive unattended.
