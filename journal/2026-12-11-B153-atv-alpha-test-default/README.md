# B153: MX vs. ATV materials with no alphaTestOnOff draw untested

Result: fixed. Reproduced: yes.

## Bug

- R97 found that MX vs. ATV's default material has the alpha test off (ATE 0). MX Unleashed's default has it on.
- The port used MX Unleashed's default for every `.psm`.
- Glamis's `nat03eco.psm` sets `alphaReferenceValue` 120 and no `alphaTestOnOff`. The port made the cutoff 242, so it dropped most leaf texels. The bush leaves came out speckled.

## Before / after

- Shot command: `target/release/openmx --mods ~/repos/openmx-mods/out/mods --track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu --foliage original --shot <png> --shot-pose 2880,459.7345,2880,-90,-8,85`, run under `./kit display`.
- `before.png`: main's code (this branch before the change). Holed, speckled leaf edges.
- `after.png`: with the fix. Filled, soft olive bushes.
- `before-after-3x.jpg`: crop x 260-460, y 180-310, at 3x. Before on the left, after on the right.
- The after matches the right panel (the target) of `journal/2026-12-11-R97-glamis-alpha-test-default/hill-bushes-3x.jpg`.

## What changed

- `crates/game-render/src/scene.rs`:
  - New `MaterialGame` (`MxUnleashed` default, `MxvAtv`).
  - New `Material::parse_for(text, game)`. A missing `alphaTestOnOff` (or `alphaTestOnOff_1` in a two-texture pass) takes the game's default.
  - `Material::parse` is MX Unleashed's and is unchanged.
  - `Surface::of` is unchanged. An untested ATV material draws every texel, blended where it blends, and writes depth.
- `crates/game-render/src/world.rs`: new `Assets::set_material_game`. The ride's own models (`Assets::own`, the bike and rider) stay on MX Unleashed's default whatever it is set to.
- `crates/openmx/src/main/ride.rs` (not in the task's file list, needed to switch it on): on an `mxvatv_` track, the scene's props and the ecosystem plants load with MX vs. ATV's default. It is set back to MX Unleashed's right after.
- Test: `crates/game-render/tests/atv_alpha_test_default.rs`, 4 tests:
  - both games' defaults,
  - the named test is the same in both,
  - `Assets` by game,
  - the ride's own models.
- On main this test does not compile (no `parse_for`), so the shots are the repro.

## Checks

- `cargo test -p game-render --test atv_alpha_test_default`: 4 pass.
- `cargo test -p game-render --lib`: 194 pass.
- MX Unleashed has no change. Start-pose shots with the same flags, no `--mods`, no `--shot-pose`, old binary vs new:
  - nat01: 0 pixels differ.
  - free06: 12 pixels differ. Two runs of the old binary also differ by 12, so this is run-to-run noise. New vs the second old run: about 0.

## Not verified

- Other MX vs. ATV tracks. Only Glamis centre-e was shot.
  - Any ATV prop or plant `.psm` with no `alphaTestOnOff` now draws soft and untested everywhere. I looked only at Glamis.
- MX vs. ATV models loaded outside the track's props and plants still take MX Unleashed's default:
  - cars placed later in the ride,
  - machine packs (fliers, cars),
  - world tiles (`world_dress`),
  - the web shell's track view.
  - Left alone to keep the bike and other players' bikes safe. Not checked whether any of them name no `alphaTestOnOff`.
- Untamed tracks (`untamed_…`) are another game. They keep MX Unleashed's default. Their default was not read.
- No GS dump of the original's TEST register, as R97 noted.
