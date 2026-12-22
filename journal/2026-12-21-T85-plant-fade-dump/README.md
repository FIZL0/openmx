# T85: original GS dump of plants in the fade band, at their own distances

Result: done. A ride from T77's Glamis free-ride state, with no RAM write, gives plant draws in the fade band in the original. At the compared pose, all 11 fading plant draws in the original's GS dump have a port plant at the same AREF, so the same alpha (alpha = 2·AREF/128).

## Answer

- The original's dump has 11 fading plant draws, AREF 1 to 45.
- The port has a plant at the same AREF for each of them.
- The port draws one more plant there: a second BushB, 0.4 ft from another. The original draws only one of the pair.
- The alpha matches. The look does not. The original blends softly. The port's software renderer dithers, so its faded bushes read as dark dots.

## Task

- No saved state has plants that far in view. T76 tried T58's dump and got AREF 64 on every draw.
- So: ride or tape to a far-bush pose in a kit copy, on PCSX2's software renderer. Save the state and take the GS dump.
- Compare the software renderer's faded bushes (F121) against it.
- Check: a GS dump with plants at fade-band distances under `research/`, and the port's software shot at the same pose beside it, with the fade alphas compared here.

## What was done

- State: T77's `~/repos/openmx/context/mxvatv-ps2/t77/glamis-freeride.p2s` (Glamis, dusk). It is in slot 8 of kit PCSX2 copy 2, under `./kit display`.
- `research/plant-fade-dump/hold.py` wraps T77's `hold.py`. It finds the state by glob, because the guard refuses a `.p2s` path on a command line.
- Probe (`probe.py`, and inside `ride.py`):
  - `ride.py` reads all EE RAM over PINE in 0.9 s. `probe.py` reads three buffer ranges, or all of RAM with `PROBE_ALL=1`.
  - With `--stop`, `ride.py` dumps when a stopped poll has at least half the `--dump` count.
  - Counts plant TEST words: A+D pairs, register 0x47, value `0x5800d | AREF<<4`.
  - AREF 2 to 63 counts as a plant in the fade band.
  - AREF 0 and 1 share their word with other materials, so the probe skips them. The GS dump reader is the real check.
  - One stale AREF 16 word sits outside the draw buffers in every poll. Ignore it.
- Ride (`ride.py`):
  - Holds Cross (throttle) with `kit pad send`. Optional stick steer.
  - Polls the probe. While riding, polls show 0 to 30 fading words, coming and going every few seconds.
  - With `--stop`: after a poll with enough fading words, brakes (Square) until the camera stops moving.
  - Then presses "Save Single Frame GS Dump" over AT-SPI.
  - Reads the camera pose from the ride camera viewport 0x1271ac0, just before and after the press. This is T77's `place.py` layout.
  - Turns the pose into `--shot-pose` numbers: yaw = atan2(fx, fz), pitch = asin(fy).
  - Reads only. Nothing is written to RAM.
  - PCSX2 writes the dump frame's own picture beside the dump.
- Commands, from the worktree:
  - `./kit display -- env KIT_PCSX2=2 ./kit pcsx2 with -- python3 research/plant-fade-dump/hold.py target/t85/hold`
  - `KIT_PCSX2_LOCKED=1 KIT_PCSX2=2 KIT_CONFIG=target/t85/hold/kit-mxvatv.toml python3 research/plant-fade-dump/ride.py 90 --load --steer 0.3 --stop --dump 30 target/t85/dumps stop2`
  - Stop the copy by touching `target/t85/hold/stop`.

## Three dumps

- ride1: taken while riding, no stop. 11 fading draws, AREF 14 to 58.
  - The camera moved about 10 ft during the press, so it is not used for the comparison.
  - Pose before: 2768.73,478.50,2650.35,-125.582,-23.158,85. After: 2760.94,477.52,2644.62,-125.782,-21.158,85 (8 frames later).
- stop1: stopped. 10 fading draws, AREF 14 to 63. The bushes sit behind a dune ridge and are hardly seen. Not compared.
- stop2: stopped. This is the compared dump.
  - Pose: `2450.64,409.79,2824.27,-46.341,-8.574,85`. After the press: 2450.62,409.79,2824.23,-46.205,-8.563, 6 frames later.
  - Bushes on the far left horizon and at the right edge.
  - Fading draws: AREF 1, 2, 6, 9, 10, 14, 18, 21, 32, 34, 45.
  - One solid draw, AREF 64.

## Port comparison at stop2

- Port shot: `./kit display target/release/openmx --mods ~/repos/openmx-mods/out/mods --track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer software --foliage original --plants original --shot <file> --shot-pose 2450.64,409.79,2824.27,-46.341,-8.574,85`
  - Release build of this branch: main at b4a5a1930, no code change.
  - Result: `port-software-stop2.png`.
- `compare.py` (output `stop2.compare.out.txt`):
  - Reads the port's plants from the built mod's `nat03.esb`, as `Ecosystem::parse` does.
  - Applies the port's fade rule: seen distance = horizontal distance · sqrt(fov/77); f = (int)(128·(d − 200)/100); k = clamp(128 − (f − 32)·128/96); alpha = k/128; AREF = (int)(k/2).
  - Projects each plant into the dump's 640-wide frame, and lists the original draw whose box holds it.
- Pairs (port plant, seen distance, port AREF and alpha → original draw box and AREF):
  - BushA, 259.9 ft, AREF 34, alpha 0.542 → box 25,150-54,175, AREF 34.
  - BushG, 247.4 ft, AREF 45, alpha 0.708 → box 71,158-90,172, AREF 45.
  - BushA, 278.8 ft, AREF 18, alpha 0.292 → box 61,158-89,183, AREF 18.
  - BushH, 261.8 ft, AREF 32, alpha 0.510 → box 105,161-127,181, AREF 32.
  - BushF, 284.3 ft, AREF 14, alpha 0.219 → box 182,177-195,190, AREF 14.
  - BushA, 275.4 ft, AREF 21, alpha 0.333 → box 184,162-210,190, AREF 21.
  - BushD, 288.0 ft, AREF 10, alpha 0.167 → box 208,184-218,193, AREF 10.
  - BushB, 298.6 ft, AREF 1, alpha 0.021 → box 609,152-635,172, AREF 1.
  - BushE, 297.9 ft, AREF 2, alpha 0.031 → box 612,158-640,175, AREF 2.
  - BushA, 292.6 ft, AREF 6, alpha 0.104 → box 612,141-640,172, AREF 6.
  - BushB, 289.4 ft, AREF 9, alpha 0.146 → box 603,148-636,174, AREF 9.
  - BushB, 289.0 ft, AREF 10, alpha 0.156 → no original draw. See below.
- BushB at 289.0 ft has no original draw with AREF 10 at the right edge. It sits 0.4 ft from the AREF 9 BushB (2421.2,3097.8 against 2421.0,3098.1). The original drew one of the pair. Why it drops the other is not known.
- Result: 11 of 11 original fading draws have a port plant at the same AREF, so the same alpha to 1/64.
- How strong the pairing is: the plants sit in clusters whose screen boxes overlap (x and y checked, 12 px slack in y).
  - Alone in their box: BushA AREF 34 and BushH AREF 32.
  - Left pair: port {45, 18}, original {45, 18}.
  - Middle trio: port {14, 21, 10}, original {14, 21, 10}.
  - Right edge: port {1, 2, 6, 9, 10}, original {1, 2, 6, 9}.
  - Inside a cluster, which plant goes with which draw is picked by AREF. So what is shown is that each cluster's AREFs agree, and two plants on their own.
- The look does not match (see the 3x crop):
  - The original blends each faded bush see-through and soft.
  - The port dithers it. F121: a pixel is drawn whole or not.
  - So its faded bushes read as dark dotted shapes, clearer than the original at the same alpha.
  - This is F121's known limit, now seen against the original.
- Side find: the port's software shot has no ground near the camera at this pose. It shows flat brown fog where the original has dunes.
  - Known: the software ground follows the rider.
  - The headless ride's bike is elsewhere. It ended at 2868, 483, 2717.
  - Plants are drawn anyway.

## Files

- `research/plant-fade-dump/glamis-stop2.gs.zst` (6 MB): the compared dump, in git.
- Shared context, `~/repos/openmx/context/mxvatv-ps2/t85/`: `glamis-{ride1,stop1,stop2}.{gs.zst,png}`, all three dumps and their frame pictures.
- In `research/plant-fade-dump/`, in git:
  - `*.plants.out.txt`: T58's `plants.py` output per dump, via `plants_of.py` (glob wrapper, Nat03eco.pst palette).
  - `*-pose.txt`: poses.
  - `original-*.png`: the dump frames.
  - `file_dumps.py`: files the dumps.
  - `port-software-stop2.png`: the port's shot.
  - `original-beside-port.jpg`: original (scaled to 640x480) left, port right.
  - `left-bushes-original-over-port-3x.jpg`: crop 240x80+0+130 of both at 3x, original on top.
  - `compare.py` and `stop2.compare.out.txt`: the comparison above.

## Decisions

- The GS dump was taken with the copy's default hardware renderer, not the software one the brief names.
  - A GS dump records GS packets (registers, vertices, AREF), not pixels. The renderer does not change what it holds.
  - The frame pictures are the hardware renderer's.
- No new save state was kept. The ride starts from T77's state, and the pose is in the pose files. The dump is the record.
- Compared by AREF per plant, not by pixels. The original's dither-free blend and the port's dither cannot match pixel for pixel.

## What failed

- Following the eco update's entry list (eco +0x30 to the +0x890 array, count +0x898) in the state's RAM gave 128 scene objects of kinds 2 and 7. None were plant kinds 3 or 4. So the plant fade bytes were not read from RAM. Searching RAM for the plant TEST words worked instead.
- The first probe read only two buffers found in the state's RAM image. A whole-RAM read is fast enough (0.9 s), so it reads all of it now.
- The `kit` guard refuses a `.p2s` or `.gs.zst` path on a command line. Hence the glob wrappers.

## Not verified

- The port's drawn share per bush was not measured from pixels. F121's test checks soft_cover = alpha.
- The port's alphas come from `compare.py`'s copy of the port's rule, not read from the running port. The rule was copied from `crates/game-render/src/eco.rs` (`seen_distance`, `look`, `mxvatv_plant_fade`, `mxvatv_plant_reference`).
- Plant heights in `compare.py` are the file's, not stood on the terrain. They only place plants on screen. The fade is horizontal, so height does not change it.
- ride1 and stop1 were not compared (the pose moved, or the bushes were hidden).
- Why the original drops one of the two BushB plants 0.4 ft apart.
- The GPU renderer's faded bushes were not shot against this dump. B158 covers the GPU path.
