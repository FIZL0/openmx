# F97 — the maps' ground from pages alone

2026-12-04. Task: F97 (the iPhone's views pass, from T18).

Goal (from the brief): add a switch that paints the maps' ground from their baked pages
alone, time it like T18, and make it the Phone preset's ground if it removes most of the cost.
Time the far stand-in apart first, since T18's switch hid it too.

Done: the maps' ground is painted from the baked pages alone under Reduced detail (the Phone
and Low presets). At `mxu_free07` on the iPhone the GPU frame went from about 9.5 ms to about 6.1 ms. Details in [the note](../../f97/2026-12-04-maps-ground-from-pages.md).

- Stand-in timed apart: about 1.4 ms at most.
- Maps' ground alone: about 6.5 ms before, about 3.2 ms with pages alone.
- The `views-off.txt` cycle gained `stand-in`, `splat` and `near` steps.

## Decisions

- Pages alone everywhere, not beyond a short distance. The 60 ft reach saved 0.5 ms of about 3.5.
- Keyed on Reduced Model Detail, not on the Phone preset by name. The presets are just rows, so a
  custom pick with Reduced gets it too. Low gets it as well, which suits a cheap preset.
- The splat fades over 40 ft at the reach. So a reach between 0 and everywhere has no hard line.
  The reach stays in code for a later look, e.g. a bigger reach on faster phones.
- Past the reach a map shows its baked page with its detail map, as a map without the splat does. The spec review found the detail map was read even at full splat; it is now read only where the splat does not fully cover it, so Full pays nothing extra. Phone's timing is unchanged by this (its pixels never ran the splat).
- The phone was put back: `settings.txt` restored (video = auto), `views-off.txt` removed, app
  on the title screen, lock freed. The iPhone keeps the F97 build (272e38dc9).

## Not verified

- A moving ride with pages alone was not timed (standing only).
- The look was judged from screenshots at about phone size only. No side-by-side picture was
  kept, since the screenshots' step could not be matched for sure.
- Low preset on desktop was not looked at.
- The web (WebGL) build's shader was not run in a browser. The naga validation in the tests
  covers the shader text.

Next: a moving timing of the Phone preset, and maybe a reach by device class if faster phones have room.
