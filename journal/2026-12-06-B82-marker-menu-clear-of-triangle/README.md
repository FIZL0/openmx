# B82: the marker menu stands left of the touch pad's face buttons

With the touch pad up (iPhone and browser), the session marker menu in the top right was drawn over the △ button. It was seen in the `research/p402` pictures. It now moves left until it is clear of the face diamond.

## What was done

- Reproduced first. A new test, `with_the_touch_pad_up_the_marker_menu_is_under_no_control`, in `crates/openmx/tests/ride_hud.rs`, failed on the unchanged code:
  - "2556x1179 fps false Slot(1): a marker menu sprite at [553.69, 64.75, 707.05, 140.92] (menu [554.69, 65.75, 151.36, 74.17]) is under the pad's control at [652.94, 122.81, 724.18, 194.04]" (△ on the iPhone frame).
- The test checks seven windows:
  - iPhone 15 Pro with kept insets.
  - Browser phone 844x390 and 1688x780 at 2 to one.
  - Small phone 667x375.
  - Big phone 932x430.
  - Desk 2560x1080 and 1280x800.
- Each window runs with the fps line on and off. It covers few slots, the spawn picked, and nine slots with two other players' pills.
- Every marker menu sprite must pass these checks:
  - Under no pad control, including the small CAMERA, PAUSE and CLUTCH and the d-pad.
  - Inside the frame.
  - Right of the score bar.
  - In the top half.
  - With no pad, nothing moves.
- Fix in `crates/openmx/src/ride_hud.rs`:
  - The top-right column gets the touch pad's room.
  - The marker menu is measured where it would draw.
  - If it reaches below the top of △, it moves left so its right edge is left of △. If it reaches as low as the top of □, it moves left of □ instead.
  - The moves use `touch_room`'s `left_of_the_faces` and `over_the_faces`.
- `touch_room.rs` did not need changes.
- The camera toast and the join cue under the menu are not moved. That was not part of the task.
- Tests: the new test passes. The whole `ride_hud` test file passes, 101 tests.
- Pictures, made with a throwaway probe test that was removed. The probe rastered the HUD with the pad's controls drawn as plain boxes, with no labels.
  - `research/b82/touch-hud-iphone.png`: the iPhone's inset frame, 734x393.
  - `research/b82/touch-hud-browser.png`: 844x390.
  - The menu now sits between PAUSE and the face buttons.

## What failed

- None worth noting.

## Not verified

- Not tried on a real iPhone or in a phone browser. The person asked not to test on the iPhone 15 unless needed. Only the test and the rastered pictures were used.
- The pictures draw the controls as plain boxes, not the pad's own art.
- The camera toast and the join cue under the menu were not checked against the pad.

Next: look at the marker menu on the iPhone next time it is in hand.
