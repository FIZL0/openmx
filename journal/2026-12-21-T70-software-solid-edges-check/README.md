# T70: check software renderer solid plant edges (Glamis nat03)

Waits on B157 (software renderer: Glamis bushes still speckle).

- B157 is still open on main.
- `crates/game-render/src/raster.rs` has no commit since T56's shots, so the software path is unchanged.
- Re-shooting now would only repeat T56's `centre-e-hill-bushes-after-b153-3x.jpg` (still speckled).
- Blocked with `--after B157`; on reopen, run `journal/2026-12-11-T56-glamis-solid-plant-edges/shoot.sh --renderer software` and compare the hill bushes (crop x 260-460, y 180-310) with the GPU shot.

**Not verified**: the software shot itself. Its fix (B157) has not landed yet.
