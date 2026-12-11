# R93: why the port's Glamis (nat03) plants are brighter than the original's

Result: cause found, read from the original's own memory. The original lights plants with the ambient light's colour alone. The port adds the sun's warm colour. Fix queued, not made (research task).

## Answer

- The original does not use the sun's colour for plants. Its plant diffuse colour is the same colour as its ambient: Nat03's ambient, 137,141,170.
- The port lights plants as ambient + sun colour (212,179,122) × lambert. That is up to 1.37, 1.25, 1.15 in a full sun-facing face. The original tops out at 1.0, 1.0, 1.0.
- So the port's plants are brighter, and warm (tan). The original's are dimmer and cool-neutral (dark olive). This matches the R91 look.
- `EcoAmbientScale` and `EcoDiffuseScale` are not the cause: they are 1,1,1 in Nat03 and the live values read 1.0. The port ignoring them changes nothing here.

## How it was found

- Per-frame light setup in the original: `FUN_00471a40` (atv.c:386400).
  - It takes light object 0 of the scene (`FUN_00130100(scene, 4, 0)`), its colour at +0x30..+0x38.
  - Ambient to renderer +0x1d40 = colour × scale at +0x1d60.
  - Diffuse to renderer +0x1d50 = the same colour × scale at +0x1d70.
  - Scales are set by `FUN_00470260` and `FUN_00470280` from the scene's Eco keys.
- The strip light builder `FUN_00473620` (atv.c:387266, ends near 387650) then makes, per direction, `min(128, ambient×128 + diffuse×128 × k)`.
  - `k` = 0 floor + dot × (top − floor). Floor is `DAT_0052ce00`, top is `DAT_005250d0`.
  - The sun direction it uses is scene object 2 (+0x50, +0x58): horizontal only, the height is dropped, then normalised.
  - It makes three such directions, from the camera matrices (0x2f0, 0x270 in the camera).
- Live values, from the Glamis state in kit copy 9, slot 8 (SLUS-21104 .08.p2s, its `eeMemory.bin`):
  - Renderer at 0x1c13b30.
  - +0x1d40..: 0.537, 0.553, 0.667 (= 137,141,170 / 255). Ambient.
  - +0x1d50..: 0.537, 0.553, 0.667. Diffuse. The same, not the sun's 0.83, 0.70, 0.48.
  - +0x1d60.. and +0x1d70..: all 1.0.
  - Floor 0.0, top 1.0, so k is the plain dot, 0 behind.
  - Scene light list entry 0 is the ambient (colour as above). Entry 1 is empty.

## Port against original, light per lambert (numbers, not pictures)

| lambert | port r,g,b | original r,g,b |
|---|---|---|
| 0 | 0.54, 0.55, 0.67 | 0.54, 0.55, 0.67 |
| 0.25 | 0.75, 0.73, 0.79 | 0.67, 0.69, 0.83 |
| 0.5 | 0.95, 0.90, 0.91 | 0.81, 0.83, 1.00 |
| 0.75 | 1.16, 1.08, 1.03 | 0.94, 0.97, 1.00 |
| 1 | 1.37, 1.25, 1.15 | 1.00, 1.00, 1.00 |

- The port's light is not clamped (`gpu/wgsl.rs` vertex shader, `lit`). The original's is clamped at 128 (= 1.0).
- Port code: `world.rs` `vertex_light`, used by `eco.rs` `appearance` and the GPU vertex shader.

## What failed / not done

- No before/after picture of the port against the software-renderer original. A fix is a code change; this task may not change code. The follow-up carries that check.
- The three-direction layout of `FUN_00473620` was read only as far as the colour and the sun direction. How the strip uses its three results per vertex (which normal picks which) is not traced.

## Not verified

- That the same light also lights the original's bikes and other models. Plants are shown to use it; the other callers of the renderer's +0x1d40/+0x1d50 are not listed.
- That vertex colour (paint) is multiplied after the clamp in the original. Assumed from the port's matching look in R91, not read.
- Other tracks: only Glamis' state was read. Tracks with a sun colour near their ambient would show a smaller gap.
- The fix's effect on the picture. No port run was made, on purpose (research task, no code change).
- The plants' brightness on the ridge and `lm-billboard_fullbore_05` poses: not re-shot. The cause is by lights, not by pose, so it should hold.
