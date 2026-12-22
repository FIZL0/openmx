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

(see below)
