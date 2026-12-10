# F114: 16-Bit Colour, K89's option B, off by default

Result: built. The person approved K89's option B "as an option but leave it off by default".

## What it does

- New Graphics tab row "16-Bit Colour" (Picture section, after Model Detail). Off by default.
- settings.txt key `colour16 = on`. Written only when on.
- Command-line flag `--colour16 on|off`.
- Changes mid-ride from the pause menu too.
- Renderer switch `frame16` in `crates/game-render/src/gpu.rs`.
- When on, the frame goes through the stretch pass, as display blend does.
- The final copy to the screen copies the original's PSMCT16S frame.
- Each of the copy's two draws adds the GS's 4x4 dither entry for the PS2 pixel under it:
  - The plain copy goes first.
  - The display blend (B93b) goes over it.
- The dither table is DIMX 0x6071243571603524, the PS2's standard table. K89 read it from R87's GS dump.
- The sum is clamped to 0..255, then cut to 5 bits (low 3 bits zero).
- The blend is (Cs + Cd)/2, rounded down. Cd is the already-cut plain copy.
- The PS2 pixel is the frame over 640x448. Above that size, one dither cell spans several screen pixels, as the original stretched.
- The overlay (HUD) stays 8-bit.

## Code

- `crates/game-render/src/gpu/scale.rs`: UPSCALE_WGSL, Upscale::draw's new `ps2` argument, frame16_ps2.
- `crates/game-render/src/gpu/views.rs`: takes the stretch path when frame16 is on.
- `crates/openmx/src/menu.rs`
- `crates/openmx/src/menu_pages.rs`
- `crates/openmx/src/main/args.rs`
- `crates/openmx/src/main/parse_args.rs`
- `crates/openmx/src/main/front.rs`
- `crates/openmx/src/main/ride.rs`

## Tests

- `crates/game-render/tests/frame16.rs` (new, GPU). Passes.
  - A board with a grey ramp at 640x448.
  - With the switch on, every pixel equals the 8-bit picture put through the GS sums, with and without display blend.
  - Mean loss over the board is between 3 and 4.5 levels.
- `scale.rs` unit test.
  - The table equals DIMX's entries.
  - The shader's two words are DIMX's halves.
  - to16 examples.
  - Mean loss about 4 over all levels.
- `menu.rs` unit test: off by default, not written unless on, round trip.
- `display_blend.rs` still passes.

## Check (before and after vs original)

- Page: `journal/2026-12-10-F114-16-bit-colour/F114.html` (one-file copy of `page.html`). Shots are in `shots/`.
- Run page copy: https://omarchy-corsairai.beetal-ling.ts.net:8771/p/openmx/concept/F114?t=isZEnai2Em7HDTou0e07D_VZ
- Shots at B107's free09 pose and B94's sx24 pose, 960x720. Same commands as K89, plus `--colour16 off|on`.
- Originals:
  - `context/shots/b107/original-free09.png`
  - `context/shots/b93/original.png`
- Whole-frame mean:
  - free09: 91.6 -> 86.8.
  - sx24: 65.7 -> 60.8.
  - About 5 levels. K89/R87 measured 4.8 on the original.

### Ground patch gaps

Port minus original, mean of rgb, in levels.

free09 (off / on):

| patch | off | on |
|---|---|---|
| near_l | -1.0 | -5.7 |
| near_r | -3.7 | -8.3 |
| mid_r | +3.0 | -1.3 |
| mid_l | -2.7 | -7.3 |
| bank_l | +5.0 | 0.0 |
| mean gap size | 3.1 | 4.5 |

sx24 (off / on):

| patch | off | on |
|---|---|---|
| dirt_mid_l | +1.0 | -3.7 |
| dirt_mid_r | +1.0 | -4.0 |
| dirt_near_l | +4.3 | +0.3 |
| dirt_near_r | +1.3 | -3.0 |
| dirt_far | +1.0 | -4.0 |
| mean gap size | 1.7 | 3.0 |

## Finding

- Since K89, free09's ground is already close to the original with the setting off.
- K89 had a gap of 8.9. Now it is 3.1.
- Turning the setting on makes both tracks 3-5 levels too dark.
- That backs keeping it off by default.
- Something else in the port already stands in for the 16-bit loss. Or the earlier gaps were closed by other fixes (B117 etc.). Not found which.

## Sky

- On: shows the original's dither grid on free09's sky.
- Off: smooth.
- On's grain looks stronger than the original's PCSX2 screenshot. That screenshot is scaled to 1284x963, so it is softer.

## What failed

- `agent-runner publish-page` could not publish to claude.ai. Its one-shot balked at the 500 KB inlined page.
- The run page copy works.
- The gate failed three times.
  - 1) The gate output was cut by `tail`, so the first failure was not seen.
  - 2) `crates/openmx/tests/menu.rs` builds a full Settings and lists the Graphics tab's rows: added `colour16` and the 16-Bit Colour row to both.
  - 3) `crates/openmx/tests/original_mode.rs` failed on its "graphics:" line: this session's shell has no WAYLAND_DISPLAY, so the shell drew in software, which prints no graphics line. It passes with WAYLAND_DISPLAY=wayland-1 (74 passed). Fixed the test: it now skips, with "skipped: no GPU window", when the shell says "renderer: software".

## Not verified

- The software (CPU) renderer. The setting does nothing there; its help text says so. Not built for it.
- The Graphics tab row was not looked at on screen. Menu shots need a private weston and leave settings.txt in the checkout.
  - The row is the same on/off row type as Show FPS.
  - The settings round trip is unit-tested.
- A phone or the web build. Not run.
  - The shader is checked by the gate's naga shader test.
  - It was run on this desktop's GPU only.
- Grain strength against the real PS2 screen. The original shots are scaled PCSX2 captures.
- Why the port without the setting already matches the original's levels on both tracks.
- original_mode's graphics checks are skipped when the gate has no display; they passed here once with WAYLAND_DISPLAY=wayland-1.
