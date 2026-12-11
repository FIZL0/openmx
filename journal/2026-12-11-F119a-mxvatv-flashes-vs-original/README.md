# F119a: MX vs. ATV's camera flashes against the original in PCSX2

Result: the original lights about a quarter as many flashes as F119's port. Fixed: the port now loads every 4th numbered flash, as the original's scene loader does. Steady counts match; the burst was not seen live.

## What I did

- The desktop was locked (`hyprctl` shows a session lock). So I ran a private `weston --backend=headless --renderer=gl --shell=kiosk --socket=f119a`.
- I started kit copy 9 on that display with `WL=f119a bash k.sh pcsx2 start`. PCSX2 ran fine there.
- `k.sh` is T60's `k.sh` with the display taken from `$WL`. It uses its own `kit.toml`.
- That `kit.toml` is a copy of openmx-mods' mxvatv kit.toml. It sets `vsync_addr = 0x3fa6d8` (V69's frame counter), so `kit pine watch` runs. With "auto", the watch refused.
- Loaded state slot 5 (T42's Free Ride track list).
- Pressed Down 47 times with T60's `downs.sh` to reach San Diego (SX04). Then Cross, Cross (Start Event), and a 40 s load. Free ride on SX04.
- `kit pine save 8` and `kit state ram 8` gave a RAM image.
- `scan.py` found the floor word 0.0025 (0x3b23d70a). It sits with the activity's `[CameraFlash]` levels at 0x70ee3c–0x70ee50: 2.0, 0.06, 0.085, 0.04, 0.03, 0.0025. Then `NumFlashGroups` 3.
- Three flash objects were found. Each has vtable 0x3d2580, and the object is the vtable word minus 4. They sit at 0x12f7950, 0x12faad0 and 0x12fcd50.
- I watched the lit counts for 300 frames (`freeride-counts.txt`).
- I watched the queue head of the third object, 0x12fcd50, for 120 frames (`freeride-group3-head.txt`). That object is group 1 (CameraFlash01).

## Object layout

Offsets are from the object. This is MX vs. ATV's layout. It is Unleashed's object shifted by 0xc.

- +0x24: hidden pool size.
- +0x2c: pool data.
- +0x34: pool capacity, 500.
- +0x3c: queue.
- +0x40: lit count.
- +0x44: queue head.
- +0x48: ring length.
- +0x4c: ready.
- +0x50: brightness.
- +0x54: floor.

## What the original does on SX04

- Pools hold 354 (CameraFlash03), 311 (CameraFlash02) and 498 (CameraFlash01). That is 1,163 flashes.
- The scene file holds 1,416, 1,244 and 1,992. That is 4,652, exactly 4 times the pools.
- Lit at the floor: 0, 0 and 1, for the whole watch.
  - 0.0025 times 354 and times 311 truncates to 0.
  - 0.0025 times 498 gives 1.
  - So one flash is lit in the whole stadium at a time.
- Group 1's queue head (object 0x12fcd50) moves every 12 frames at 60 Hz. That is every 6 ticks, the same as the port.
- `match.py` matched every pooled model's position (model +0x60) to the scene file. All 1,163 were found.
  - They are the 4th, 8th, 12th and so on numbered flash in scene order.
  - The count runs over all three names together.

## The code

- The scene loader at 0x31f44c (in the boot program) reads each entry's SLT. It runs a case-insensitive "contains" test (0x26cc80) against "cameraflash" (string 0x3abb6f).
- On a hit, it adds 1 to a counter at 0x44c738.
- It loads the model only when the counter is a multiple of 4. Otherwise it returns without making the model.
- A constructor at 0x317f00 zeroes the counter once per scene load.
- After the load, the counter read 4,652.
- No disc scene of MX vs. ATV holds a name with "cameraflash" other than CameraFlash01-03. I checked all the mxvatv_* mods.

## The port before and after

- Before (F119):
  - Pools 1,992, 1,244 and 1,416.
  - Lit 4, 3 and 3 a batch, 10 in all.
- After:
  - The port now counts every scene model whose name holds "cameraflash" (any case), in scene order, and keeps only every 4th (`loaded_models` in `crates/openmx/src/camera_flashes.rs`), as the original's loader does. The others are dropped from the scene.
  - It runs only on a scene with numbered flashes (MX vs. ATV's), so Unleashed's tracks are untouched.
  - Groups are still counted from all numbered flashes before thinning.
  - A spec review pointed out that the first version counted only the numbered flashes. That gave the same result on every disc scene (no other name holds "cameraflash"), but it was not the original's rule, so it was changed.
  - Pools 498, 311 and 354.
  - Lit 1, 0 and 0, as the original.
- A player's win in the unit test now peaks at 20 to 32 lit in group 1. It was 80 to 120.
- A headless port run on mxvatv_sx04 prints "stadium: 1163 camera flashes in 3 groups, floor 0.0025".
- Unit tests in `camera_flashes`: 6 pass.

## Tried and failed

- A stunt burst in free ride.
  - I held Cross with the left stick forward and pushed the right stick with R1.
  - The right stick turned the camera. No trick scored, and the brightness never moved.
  - The log was deleted.
- `kit pine watch` with `vsync_addr` "auto" refused ("No frame counter known yet"). The scratch kit.toml fixed it.
- `kit dis` has no ELFs built for MX vs. ATV here. So `dis.py` disassembles the RAM image with llvm-mc instead.
  - R5900-only words throw its line order off by one after each.

## Tools in the folder

- `k.sh`: starts copy 9 on the display named by `$WL`.
- `kit.toml`: the scratch kit config, with `vsync_addr` set.
- `scan.py`: prints the words around every copy of one word in a RAM image.
- `pool.py`: lists the original's flash pools as model pointers, with the floats each model holds.
- `match.py`: finds which scene flashes are in the original's pools.
- `refs.py`: finds the code that builds a given address with lui plus addiu, ori, lw or sw.
- `dis.py`: disassembles a range of a RAM image with llvm-mc.
- `freeride-counts.txt` and `freeride-group3-head.txt`: the pine watch logs. The second one is group 1's head, despite its name.

## Not verified

- No race was ridden. The brief asked for an SX04 race and a top-3 finish. Only a free ride was watched.
- The finish burst and the stunt burst were not seen in the original.
  - A top-3 finish needs a whole SX04 race won by blind pad presses. The stunt attempt scored nothing.
  - The burst runs the same object's code as Unleashed's (F119). It now runs on the same pool sizes. Its live counts were not read.
- Other tracks (FS, MC, other SX) were not watched.
  - The loader rule does not depend on the track. So they should thin the same way.
- The counter's phase could differ.
  - The constructor zeroes it at each scene load. It read 4,652 after one load from the menu.
  - A second track load was not checked.
- Copy 9's scratch state slot 8 was overwritten by my save. `kit.toml` marks slot 8 as scratch.
