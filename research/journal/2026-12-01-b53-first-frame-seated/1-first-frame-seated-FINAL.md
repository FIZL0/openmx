# 1 — the first frame of a ride is seated (FINAL)

Task B53. 2026-12-01.

## The symptom

- `openmx --track free06 --headless --frames 8 --shot-frame 2 --shot x.png` showed the rider blending out of
  the bind pose on a ride's first frames: arms out, body low behind the seat. It lasted about 10 frames.

## What causes it

- On a ride's first frame the body's motion restarts.
- The cross-fade ramp goes to 1.
- The snapshot it fades from is the body's node tree. Nothing has posed that tree yet, so it is the bind pose.
- The fade lasts 1/3 s (blend rate 3/s).

## What the original does

- Booted free06 in a PCSX2 kit copy (copy 1, on a Hyprland headless output) with `research/b53/first_frames.py`.
  It is R52's scripted boot, then grim screenshots on every new frame counter value.
- No pause: `/dev/uinput` is root only, so the pad server cannot run.
- Frame counter 1 is still the loading screen. 3-6 are an orange fade.
- The first shot in the open (frames 7-11) has the rider seated, hands on the grips, feet on the pegs.
- So the original covers its first ticks with the loading screen's fade. It never shows a bind pose blend.
- The shell has no such fade.

## The fix

- `crates/game-render/src/rider.rs`, `Body::posed_by`: on the body's first restart (nothing has posed it yet),
  the pose the frame asks for is applied with its fade ramp at zero, before the snapshot is taken. The fade
  then runs from the seated pose.
- New fn `settled` in the same file: the blend with its ramp at zero.
- Only the drawn pose changes. The body's clocks and states are the simulation's and are untouched.
- `Body::pose` (the bike's 28-slot driving, used only by tests) still starts from the bind pose. The V8 test's
  doc now says so.

## The test

- `crates/game-render/tests/body.rs`, `the_first_frame_of_the_shells_own_ride_is_seated`.
- First frame of `Body::ride`: feet 0.99 and hands 0.16-0.20 from the chassis anchors. The bind pose gives 5.05
  and 3.5.
- The first 20 frames all stay under 1.5.

## Shots

- Not committed. They are under `context/shots/b53/`.
- `before-*.png` and `after-*.png` at frames 0, 2, 6 and 12.
- The original's shots are in `context/shots/b53/orig/`, as `f*.png`.

## Not verified / not 1:1

- The original's own pose during its hidden first ticks was not read. Its rider may well blend out of the bind
  pose behind the loading fade. The port now skips that blend rather than hiding it.
- The original's shots were taken without pausing, so each spans 4-5 frame counter values.
- Only free06 was looked at in the original.
