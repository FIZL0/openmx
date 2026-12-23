# B171a: uploads without a graphics card

## Task and result

- The task was the rest of B171: its journal, its spec review, and a measurement on real Windows.
- Result: a nat01 race with 4 riders on Windows' Basic Render Driver now holds 3.4 to 4.7 fps the whole ride.

## Setup

- Real Windows 11 in a local VM, 8 cores, no graphics card.
- Windows gives the Microsoft Basic Render Driver (Dx12, draws on the processor).
- 1280x800 window, nat01, 4 riders, race bot, release build.

## Reproduced before the fix

- Check: "clearly above 2 fps from the first seconds".
- Before B171 (320156e86), two 40 s rides: 1.0 to 1.9 fps, 801 and 811 ms a frame.
- With B171 (533e4d7be), on main: FAILED. Two rides:
  - 2.5 to 3.4 fps at first, 1.3 to 2.7 when riding.
  - 492 and 504 ms a frame.
- Why B171's check missed it: it measured on llvmpipe on Linux, which has not got this cost.

## Cause

- Every frame writes buffers with wgpu's `queue.write_buffer`:
  - ground indices, model instances, sun casters, particles, glows, HUD sprites.
- On this driver a buffer copy out of upload memory runs at about 7 MB/s on one thread.
  - 64 KiB takes 9.8 ms. 2 MiB takes 308 ms.
  - Measured with a small wgpu program.
- It depends on bytes, not on the number of writes.
- Likely reason (not proven): the driver reads uncached memory one element at a time.
  - A copy between two ordinary buffers of 2 MiB takes 0.6 ms.
- The time is outside the frame's GPU times, as the copies run before the first pass.
- The ground's indices alone cost up to about 250 ms a riding frame.

## How it was found

- Rides with parts left out:
  - Nothing drawn at all: still 3 to 5 fps riding.
  - Nothing drawn and no ground index writes: 10.6 to 12 fps, no drop when riding.
  - With no instance, caster, sprite or glow writes either: 55 to 60 fps.

## Fix

- New module `crates/game-render/src/gpu/uploads.rs`.
- On this driver only (adapter is the processor and the backend is Dx12), the frame's buffers are gathered into one Rgba32Uint texture.
  - The texture is copied from into the buffers.
- 2 MiB takes 19 ms, not 308 ms.
- Every other adapter keeps `write_buffer`.

## After

Same job, same window, side by side:

- B171's build: 1.6 to 3.2 fps.
- With the fix: 3.4 to 4.2 fps, 253 ms a frame.
- With no graphics flags (the game's own Auto), 45 s: 3.5 to 4.7 fps.
- First full second: 3.9 to 4.2 fps with the fix, 2.7 with B171's build.
- Split screen, side by side: 1.8 to 3.0 fps before, 4.1 to 4.9 after. Picture looked at.
- From the menu (Race, National, Seneca Butte, 3 laps, 4 riders): 4 fps in four pictures, read off the screen. The rider stood at the gate. The menus, a free ride and the pause menu draw right.
- Riding no longer slows it.
- Picture checked in the VM: ground, trees, models and HUD all there.

## Tried and not used

- VSync off, no sun maps, no ground meshes, simpler stretch shaders: no gain.
- A finer Windows timer (1 ms): no gain in the small wgpu program. Not tried in a ride.
- Mappable staging memory: same slow speed.
- A mapped index buffer with no copy: would skip the copy. It needs an extra device feature, and drawing would then likely read the slow memory every frame. Not measured.

## What is left

- About 200 ms a frame is drawing itself. Stretching the 40% picture over the whole window is about 90 ms of that.
- Next idea: a smaller window surface, and let Windows stretch it.

## Tests

- uploads.rs: `the_bytes_arrive_either_way`, `only_windows_own_processor_driver_goes_through_a_texture`.
- gpu/tests/ground.rs: `a_frame_is_the_same_with_its_buffers_sent_through_a_texture`.

## Spec review

- Nothing missing in the code.
- Fixed: the module's comment stated the likely reason as fact.
- Fixed: added the first second's fps, and a race started from the menu.
- Fixed: B171's journal gave two first-second figures with no word on why.
- The upload path is not in the task's words. Kept: it is the fix the measurement led to.

## Not verified

- A real PC with no graphics driver (only the VM).
- The fps of the menu-started race while riding (only at the gate). The menus' own fps was not measured.
