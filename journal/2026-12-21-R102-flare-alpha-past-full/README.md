# R102: flares whose alpha times 1.64 goes past full strength

Austin FMX (`mxvatv_fs02`) MoonFlare01, flareAlpha 90, size 80: alpha x 1.64 / 128 = 1.153.

## Port side: done

- The port clamps the flare's alpha at 1. `gpu/glows.rs` GLOW_WGSL: `clamp(t.a * tint.a, 0, 1)`, blend `SrcAlpha, One`.
  The moon's texels are opaque, so on the disc the added light stops at 1.0 times the picture.
- Measured (port, GPU renderer, 640x480, sun-up pose, with minus without; `rings.py`):

| flareAlpha | tint alpha | total added (k) | ring r8 | ring r40 |
|---|---|---|---|---|
| 70 | 0.897 | 1242 | 136.0 | 133.7 |
| 78 | 1.000 | 1383 | 151.5 | 149.0 |
| 90 (Austin) | 1.153 | 1385 | 151.6 | 149.1 |

  90 draws the same as 78: clamped. 70 to 78 scales with alpha (ratio 0.897).
- So with the gain, anything above alpha 78 draws at the picture's full strength in the port.
- CPU rasteriser (`glow.rs`/`raster.rs`) does not clamp the alpha, only the summed light at 255. Not the shipped path; the GPU one clamps. Noted, not changed.
- Poses (`fs02.poses`): eye = start camera (447.9, 116.3, 433.4) raised 40 ft; moon yaw 133.85, 29.7 degrees up (Position minus TargetPosition = 740.3, 585.6, -711.2). sun-up pitch 9.7, sun-mid 19.7, sun-edge yaw 110.25.
- Port shots: `tmp/r102/port/{with,without,a70,a78}` (not in git).

## Original side

- Kit copy 9 (PCSX2 v2.9.192): slot 5 (Free Ride track list), 3 Downs to Austin FMX, Cross twice, 75 s, `kit pine save 8`, `kit state ram 8`, `accuracy pose` (viewport 0x1d78220, matches fs02's camera). Hardware shots first, then `Renderer = 13`, restart, load slot 8, software shots, ini back to -1, copy stopped.
- A first software run was spoiled: T80 sent copy 9 a slot-5 load, 47 Downs and a screenshot at about 20:26 (it said so afterwards). Thrown away, redone clean (three files, 10 s apart).
- **Software minus hardware is nothing here.** On Austin the hardware renderer draws the moon too: the two renderers' shots differ by 0.2 levels (dither) with a peak of 39 only on the HUD. So R92's method cannot split the flare out. Instead: absolute luminance round the moon (`moon_rings.py`), original on software vs. port with the flare. Both moons are the same size (7788 vs. 7784 bright pixels).
- Original vs. port (ring means; sum within r100, k):

| pose | disc r0 to r40, original / port | r56 | r64 | sum r100, original / port clamped / port unclamped |
|---|---|---|---|---|
| sun-up | 220 to 233 / 176 to 187 | 69 / 63 | 52 / 52 | 2740 / 2495 (-9.0 %) / 2703 (-1.4 %) |
| sun-mid | 217 to 237 / 177 to 199 | 75 / 71 | 72 / 74 | 2736 / 2498 (-8.7 %) / 2705 (-1.1 %) |
| sun-edge | 214 to 242 / 176 to 193 | 68 / 63 | 50 / 50 | 2786 / 2556 (-8.3 %) / 2764 (-0.8 %) |

- "Unclamped" is the port with `FlareColor=147.6` (1.153 x 128) and `FlareAlpha=78` (tint alpha exactly 1): the same light as alpha 90 without the clamp. Its disc is 198 to 222, within 8 % of the original; rings r48 to r100 within 6 %.
- Port's flare centre is within 2 px of the original's on all three poses.

## Answer

- Port: clamps. `glows.rs` clamps the fragment alpha at 1, so flareAlpha above 78 (with the 1.64 gain) draws as 78. The CPU rasteriser does not clamp alpha.
- Original: goes past 1. Its moon disc is 18 to 22 % brighter than the port's clamped one and the totals 8 to 9 %; letting the light past 1 closes that to within 1.5 % in total.
- Only two toys are affected: Austin's `mxvatv_sx05` and `mxvatv_fs02` (flareAlpha 90). 75 (Temple of Apophis) draws at 0.96, so it is unaffected. No toy goes past 90.
- Fix queued: B163 (no code changed here).

## Against the task's check

- The check as written (software minus hardware, within 10 %) could not be run: the two are equal here. Absolute rings were used instead.
- On totals: clamped port -8.3 to -9.0 %, within 10 % but all on one side; unclamped within 1.5 %.
- On the disc itself the clamped port is 18 to 22 % low, so it fails 10 % there. The unclamped disc is 8 to 10 % low (198 vs. 220 at the low end), at the edge of the bound; so the check passes for totals, and only just for the disc, after B163.
- No test or code in `sun_flare.rs` or `sun_flares.rs`: a test of the fix belongs with B163, which is where the clamp is.

## Not verified

- sx05 (Austin supercross) itself was not shot: fs02 has the same moon toy, alpha and size, and the clamp is in the shader, not the track. The moon's position differs by track only.
- The unclamped port was simulated through the toy's colour, not a code change; the real fix may differ by rounding.
- Original's flare-free baseline is unknown (hardware draws the moon too), so the original's disc level includes whatever the sky adds there. The port's "without" picture has a faint glow at the same place (about 35 at r100 for both), so the baseline is small.
- The 1.64 gain's cause is still untraced; this only shows it also holds past 1.

## Files

- `fs02.poses`, `rings.py` (ring means of with-minus-without; R92-style), `moon_rings.py` (absolute rings), `sun-up-orig_port-clamped_port-unclamped.jpg` (left to right, 40 %).
- Shots (not in git): `~/repos/openmx-mods/out/accuracy/fs02-r102-{hw,sw}/` (the sw folder holds the clean second run, at 640x480; the spoiled run's are gone). The port's are in the worktree's ignored `tmp/r102/port/`.
- Alpha scan: `grep -rh FlareAlpha` over every toy under `openmx-mods/out/mods/tracks`: the highest is 90 (2 toys), then 75 (3), 70 (3).
