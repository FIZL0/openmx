# 1 — woken truck out of the nearby search (FINAL)

Task S505. 2026-12-01.

## What I did

- Logged the original's tick 51 on S251's images in the interpreter (`tests/woken_truck_nearby.rs`):
  image 12066, the node update chained to 12069, then once more for row 12071 with every store logged.
- The bike's nearby search (+0x7bc) holds 35 candidates, gathered before the wake on tick 44. It holds the
  truck's path mesh and not the woken truck's f.col, though the pair passes `collision_pair_filter`. No
  whole gather took the f.col in, so the wheel probe's record holds nothing.
- The original's fourth mirror is there too (536.68, -72.13, -304.18). S251's logged stretch was cut
  short, so the "no fourth add" note was wrong. The port's rear wheel on the f.col was the real difference.
- The port listed every woken truck for the wheels. Now `Ride::nearby_trucks` is filled by
  `Ride::gather_nearby` on a whole gather from `truck_wheel::woken`. It is used on the snapshot wire and in
  the hash walk only while not empty. A world that answers only `solid` still tries every woken truck.
- S207 ctruck: every lane agrees to the end of the capture (was: parts on tick 51).

## How it was proved

- `tests/woken_truck_nearby.rs` on the S251 images: the nearby search's contents and the wheel probe's record.
- `tests/replay.rs` S207 ctruck, every lane to the end; the row changed 51 -> u64::MAX.

## Not verified / not 1:1

- A fresh bike with no gather yet meets no woken truck until its first gather.
- Whether the gather's own test for the f.col (box, bound, the WITHIN_BOUND flag) and the put-away's drop
  from a kept list match the original. The port measures distance where the truck stands now.
- A two-player strike was not captured.

## Next

- None needed for ctruck.
- A capture of a bike riding onto a truck woken earlier (so a whole gather takes the f.col in) would
  check the listed side.
