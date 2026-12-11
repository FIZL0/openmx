# R91: MX vs. ATV Glamis nat03, sun flare and plants, port vs. original in PCSX2

Result: the original does draw the sun flare. Its earlier shots lacked it only because PCSX2's hardware renderer does not reproduce the z-buffer read-back the game uses for the flare's occlusion test. The port's flare is right to exist. The port's plants are brighter than the original's. Part of the cause is found.

## Answer

- Sun flare: the original draws it. Its missing flare was a hardware renderer problem.
- The port's flare is correct to exist. Its size and strength are not yet matched to the original.
- Plants: the port's are brighter than the original's.
- Cause, part found: the port ignores the scene's ambient and diffuse plant-light scales. Not proven.
- Follow-ups: see plan.

## What was done

### Flare

- Read the flare code in the original (`atv.c`, the toy reader near line 163200).
  - Constructor `FUN_004f3320`.
  - Z reference `FUN_004f3490`, field +0x38 (480 in the saved state).
  - Update `FUN_004f3770`, draw `FUN_004f3a70`.
  - Filter draw `FUN_001dc0c0` (OcclusionFlare), z-sample box `FUN_001dbeb0`.
- Flare point: camera minus light direction times 20 ft.
- Draw is gated on a 640x448 viewport.
- Toy values: alpha 50, size 250, sample 26.
- Sky material: zWriteDisabled=1, depthTestOnOff=0.
- Hardware mode, slot 8: the flare object is alive (+0x98 = 1 in frustum, toy values in its fields), yet nothing draws.
  - Poking the z reference, alpha 255 and size 700 changed nothing.
- Switched kit copy 9 to the software renderer (Renderer = 13) and reloaded slot 8.
  - A bright flare appears at the sun, over the bushes.
  - Pictures: `plants-hw-sw.png`, `live-sw-vs-port.png`.
  - The ini was set back to -1 and the copy was stopped afterwards.

### Plants

- The original's alpha test and blend match the port.
  - ALPHA register 0x8000000044 seen 287 times in RAM.
  - `nat03eco.psm` Vu1StripDiffuse: alphaBlending=1, alphaRef=120, cutoff 242.
- Brightness is the same in the original's hardware and software renders. So it is a real port difference.
- Look:
  - Original bushes are dark olive and solid.
  - Port bushes are bright tan, as if in full sun even on the shadowed hill. Edges are ragged up close.
  - Picture: `centre-e.pair.png`.
- Re-shot the port with `--plants original --foliage original`. Picture: `ce-cmp.png` (left default, right original).
  - Much of the dissolve noise goes away.
  - Plants stay about as bright. So brightness is not the dither or the level of detail.
- Why the port is brighter (part found):
  - The port lights plants as Diffuse: (ambient + sun times lambert) times vertex colour. See `world.rs` vertex_light and `eco.rs` appearance.
  - The original's `Nat03.scn` has EcoAmbientScale=1,1,1 and EcoDiffuseScale=1,1,1.
    - Read at `atv.c:305776-7` into scene +0x580 and +0x590.
    - Copied to the renderer at +0x1d60 and +0x1d70 by `FUN_00470260` and `FUN_00470280`.
  - The port ignores both keys. `mod.json` says so.

### Not found

- The exact original address of the plant shading.

### What failed

- Poking a camera pose over PINE does not stick. The follow camera rewrites it.
- So the live pose was used, and the 12-10 shots.

## Not verified

- No GS dump was taken. The hardware-vs-software experiment was used instead.
- The port flare's size and strength were not pixel-compared with the software-render original.
- The plant brightness cause is not proven.
  - EcoAmbientScale and EcoDiffuseScale are not traced, and neither is the original's eco lighting path.
  - Only dither and level of detail were ruled out, with one pair (`centre-e`).
- Ridge and `lm-billboard_fullbore_05` were not re-shot with the original plant flags.
- Software render was not checked at the other poses.

## Review notes

- Nat03.scn sets EcoAmbientScale and EcoDiffuseScale to 1,1,1, so ignoring them cannot explain brighter plants. Read the plant-light lead above as unproven; R93 must look elsewhere too (eco lighting path, vertex colours, shadow).
- The flare cause rests on the hardware-vs-software switch, not on a traced z read-back or a GS dump.
- Not checked: that the 2026-10-22 shots were also on the hardware renderer.
- Plant brightness and speckle causes are not found; this task is partial on part (2).

## Follow-ups

- R94: the speckled plant edges.

- R92: compare the port's flare size and strength with the software-render original.
- R93: find why the port's plants are brighter (plant light scales, eco lighting path).

- Plants brightness fix.
- Speckle fix.
- Port flare calibration against the software-render original.
- Note that original shots with flares must use the software renderer.

## Pictures

- `plants-hw-sw.png`: plants and flare, hardware vs. software render of the original.
- `live-sw-vs-port.png`: software-render original vs. port, live.
- `centre-e.pair.png`: plants close up, original vs. port.
- `ce-cmp.png`: port with default plant flags (left) and with original plant flags (right).
