# B171: a race with no graphics card drew at 1 to 3 fps

## What was wrong

- A race where the processor draws ran at 1 to 3 fps after B167.
- Windows' Basic Render Driver and Mesa's llvmpipe both draw on the processor.
- T93 found it on Windows 11 in a VM: nat01, 4 riders, 1.0 to 2.7 fps.
- A frame took about 900 ms to draw.
- Why Auto did not help:
  - Its step-down (`Tune`) counts any frame over 0.25 s as a pause. Under 4 fps it never steps down.
  - The auto render scale judges 30 frames at a time. At 1 fps that is half a minute, and it stops at 0.5.
  - A ride started with `--track` (what T93 ran) has no settings. Only the auto scale was at work.

## Reproduced before the fix

- Main's release build.
- nat01, 4 riders, 1280x800 window on a private weston display. That display uses pixman, so the game gets llvmpipe.
- Held to 2 CPU cores, 16 s.
- Machine load makes runs noisy. Before and after always ran side by side.

## Measured before choosing

- Fps in the first full second, then at the end of 18 s. 2 cores, side by side.
- As main: 1.3, then 3.8. The part second the ride opened in read 0.3 (B171a: likely the loading time counted in; in every B171a log read the opening second is 0.1 and the next one normal). Both are below the 2 fps the task asks for. The check fails on main.
- Render scale 0.5: 2.2, then about 4.
- Low preset: 3.7, then 6.6.
- Low at scale 0.4: 3.6, then 7.5.
- Far fog, no shadows, no filtering, reduced models, scale 0.4: 5.7, then 13.5.
- Same as above with the original's near fog: 7.1, then 23.
- Software renderer: 1.2 to 2.0. No better.

## Chosen

- The bottom of Auto's own ladder.
  - Far fog.
  - Filtering off.
  - Shadows on, at the original's quality.
  - Reduced models.
  - 40% scale.
- The original's near fog and no shadows would be faster still.
  - Not picked. Auto never goes below Far fog.
  - Not picked. The original's shadow must stay (rule of 2026-10-29).

## What changed

- `video::cheapest` walks the `cheaper` ladder to its end.
- From the menu, front.rs puts Auto's rows there when the window's adapter is the processor (`video::without_card`).
- The settings file keeps the graphics card's rows (`card_look`, `video::saved`).
  - Once the driver works, the full look comes back.
- A `--track` ride with no graphics flag starts at the cheapest rows too.
- A preset or row picked by hand is respected. So is any graphics flag.
- `AutoScale::start_low` starts the auto scale at 0.5 from the first frame, if the scale is on Auto.
- `Screen::on_cpu` now holds the "on a computer only" rule that was in ride.rs. Phones and browsers are unchanged.

## After

- Fps per second. Two side-by-side pairs, before | after.
- Pair 1: first second 1.9 | 10.6. Then 2.4 to 6.8 | 12.7 to 17.2.
- Pair 2: first second 2.0 | 10.9. Then 3.4 to 7.3 | 12.7 to 19.9.
- Through the menu on llvmpipe, the ride says:
  - "video: auto, Custom (draw far, filtering off, shadows on, shadow quality original, detail reduced, scale 40, limit off)"

## Tests

- `auto_is_at_its_cheapest_without_a_graphics_card` in tests/menu.rs.
- `the_auto_scale_starts_low_where_the_processor_draws` in scale.rs.
- tests/original_mode.rs expected full graphics from Auto. That no longer holds on llvmpipe.
  - The test now picks High by hand.
  - It passes on llvmpipe and under `./kit display`.

## Known

- On Auto with no graphics card, the menu's Original row reads Mixed.
  - Filtering off and the original's shadow are two of its choices.

## Not verified

- Real Windows with the Basic Render Driver was measured later, in B171a (see journal/2026-12-23-B171a-uploads-without-a-graphics-card).
- This change alone gave 1.3 to 3.4 fps there, from 1.0 to 1.9.
- The other test suites ran at the merge gate.

## Spec review

- Done in B171a. Findings:
  - (a) No Windows run: done in B171a.
  - (b) `card_look` (keeping the graphics card's rows in the settings file) was not in the task's words. Kept, as without it the full look would be lost once the driver works.
  - (c) Changing one graphics row by hand on such a PC turns Auto off, so the cheap rows are then saved. Left: that is what picking by hand means everywhere.
  - (d) Setting Render Scale back to Auto in the middle of a ride draws one frame at full size before the auto scale takes over. Left: one frame.
