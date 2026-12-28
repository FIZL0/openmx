# MD198a — Untamed's stadium wall wreck now replays bit for bit

Continues research/journal/2026-11-18-md198a-stadium-wall-strike. Hazard-time now replays bit for bit from row 0 to row 369, the last row, in both recordings (MD147's and MD224's). Before, it matched only to row 254.

## Why it was wrong

Two things differed from the original: what the wreck switches off, and the wall contact's points.

- The wreck reason was not set. The word the port calls `Quad::control_off` is the original's wreck reason (SLUS-21104 quad +0xc80, Untamed +0xc70). The port's wreck did not set it.
- So the last step of the pre-process, `head_tail`, did not move the centre of mass from (0, 1, 0) to (0, 1.9, 0). The original does this in 0x004b9fb0: position and last position move by to_world(new - old), about (+0.65, +0.62, -0.05) ft at the start of tick 256.
- The riding controllers kept running after the wreck.
- The wall contact's points were off. The collision record searched with the wheel sweep (`collide::sweep`, in the mesh's frame). The original searches with its ray probe, in the rays' frame. Points were up to 3e-4 ft off along the rays. Kind, order and normals were already the same.

## What changed

- `Ride::enter` sets the wreck reason. `Ride::unwreck` clears it. Every quad gets this, MX vs. ATV's too.
- Row 256 moved from about 0.5 ft off to about 0.0001 ft.
- New `RecordOn::probe_struck` takes the normal and point of each struck prop from `ray_probe::pair`.
  - A hit the probe does not find keeps the sweep's point.
  - So does a hit on something `World::collision` does not hold (moving cars, ecosystem trunks).
- Row 255 has 7 contacts in both. The 6 that MD224's rec_list column holds now match word for word.

## Suspects, checked

- The wall contact did differ. Fixed by the probe change.
- The record's push-out was right, given right contacts.
- The reason-15 wreck has no impulse of its own. It only moves the centre of mass.

## Frame time after the wreck

- Slow motion shrinks each tick's dt: 0.03333 times a factor.
- The factor falls 0.82 a second of wall clock (33 or 34 ms a frame), down to 0.18.
- Ticks through 256 are full length.
- The test's `slowed` rebuilds each dt from the ride clock (obj0 +0x448). That read may be a tick late.

## How it was checked

- The original's sim frame (0x00204ab0) ran in the interpreter beside the port, from the spawn image. It matches the recording's tick 256 with 0 words off. It gave the values at each substep.
- Test `untamed_quad_replays_md147_hazard_time_through_the_put_back` runs both recordings to row 369.
- Test `untamed_quad_strikes_the_stadium_wall_as_the_original` checks row 255's contact count and those 6 contacts.
- The spec review found that a tree's hit could be taken for a prop's with the same number. Fixed: only a prop's hit is probed again. No test strikes a tree and a prop that share a number.
- The frame times are fitted to the recording's own ride clock (33 or 34 ms a frame). The slow motion itself is only in the test.
- Skipped as mid-tick or copied reads:
  - MD147 row 255.
  - MD224 rows 0, 51, 200, 255 and 258.
  - MD147 row 180 is read before the put-back.
- No new capture was made. MD224's capture already has the record and its list.

## Tried and wrong

- Feeding the interpreter the put-back spot from the previous row made its tick 180 a few thousandths off. It must be the same row's spot.

## Tests

- `cargo test -p game-sim --no-fail-fast`, run in two parts. The first part hit a time limit at vehicle_anim; the rest ran after it.
  - Red only: atv_ground (2), atv_search (3), atv_wheel (1). All three use context/capture/md37a/r46-race-jump-side.csv, which lacks the wheelN.raw columns.
- openmx: untamed_atv, atv_clips, atv_modifiers, machine_modifiers, untamed_cars, mxvatv_cars and modifiers are green.
  - machine_packs: 4 red, from this slot's stale ATV pack (missing Cam\FC_ATVDefault.pb).
- The red ones fail on the missing files, before any comparison with the port. They were not rerun on main.

## Not verified

- Row 255's 7th contact: the capture's column ends after 6.
- The new hit points for cars that share the record, and on MX vs. ATV's and MX Unleashed's tracks: not compared with a capture as part of this task.
- A wreck seen on screen in the shell.
- A wrecked quad on MX vs. ATV's own tracks against a capture. There are no md37a race rows on this disk.
- The unwreck. Hazard-time ends still wrecked (reason 1 to row 369). Clearing the word there rests on the original's reason word going back to 0.
