# B95 — camera toast and join cue clear of the touch pad's face buttons

With the touch pad up, the camera toast and the "Press ✕ to join" cue now stand left of the face diamond, as B82 did for the marker menu.

## What I did

- New test `with_the_touch_pad_up_the_toast_and_join_cue_are_under_no_control` in `crates/openmx/tests/ride_hud.rs`.
  - Same windows as B82's test: iPhone 15 Pro inset frame, browser phone canvas 844x390 and 1688x780, small and big phones, two desk windows.
  - Cases: toast alone, join cue alone, both, both under the marker menu; fps line on and off.
  - It takes the sprites the toast and join cue add and checks that none overlaps a touch control, that all are on the frame, and that all are right of the score bar.
  - With no pad, the HUD is unchanged.
- Reproduced on the base code (before the fix): the test failed.
  - Message: "2556x1179 toast true join false markers false fps false: a toast or join cue sprite at [632.4, 64.8, 707.1, 84.4] (toast [641.3, 71.2, 702.1, 78.0]) is under the pad's control at [591.5, 68.8, 662.8, 140.0]".
  - The toast sat over △ on the iPhone frame.
- Fix in `crates/openmx/src/ride_hud.rs`, `top_right`:
  - The toast's drawing moved into its own function, `camera_toast`.
  - The toast and the join cue each measure their box first, then move left by `left_of_the_faces`, as the marker menu does.
  - After the fix the test passes, and all 103 `ride_hud` tests pass.

## Tried that failed

- My first test also required the join cue in the frame's top half.
  - On the 1280x800 desk window with the marker menu up, the cue stacked under the menu reaches y 422 of 800.
  - That is the stack's height, not the pad.
  - The top-half check now applies only without the marker menu.

## Not verified

- Not looked at on a real phone or in the browser by eye. Checked by the sprite-overlap test only (the brief's check).

## Next

- None.
