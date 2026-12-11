# T56: a port shot of Glamis (nat03) plants with solid edges

Result: partial. No port setting today gives solid plant edges. The fix is B150, still open, so the solid-edge shot waits on B150.

## Answer

- No port setting gives solid plant edges at centre-e.
- B150 is the next step. It changes the GPU path to read only the full-size texture for a material with no MipMap words. Its own Check is this same shot.
- Until B150 lands, the port's bushes stay speckled or holed.

## What was done

- Built the openmx release from this worktree (main at 257513e92).
- Shot centre-e with `shoot.sh` in this folder. Pose 2880,459.7345,2880,-90,-8,85, 640x480. Same flags as T46 and T51: `--overlay none --graphics original`, mods from `~/repos/openmx-mods/out/mods`, the 10-29 import.
- Five variants:
  - GPU default.
  - GPU with `--plants original --foliage original`.
  - GPU with the same plant flags, plus `--texture-filtering off --textures original`.
  - Software default.
  - Software with `--plants original --foliage original`.
- Original picture: T42's shot, `~/repos/openmx-mods/out/accuracy/nat03-2026-12-10/centre-e.original.png`.
- Pictures in this folder:
  - `centre-e-six.jpg`: whole frames. Top row: original, GPU default, GPU original plant flags. Bottom row: GPU original flags with filtering off and original textures, software default, software original flags.
  - `centre-e-bushes-3x.jpg`: same order. Crop x 400-640, y 300-480, 3x nearest-neighbour. The original's HUD covers much of this crop.
  - `centre-e-hill-bushes-3x.jpg`: same order. Crop x 260-460, y 180-310 (the two bushes on the hill, clear of the HUD), 3x nearest-neighbour. The fairest view: the original's two bushes are filled, the port's are holed or speckled, and under the original plant flags (GPU) both are gone.

## What was seen

- Original: bushes are soft, filled, olive blobs. No holes, no single-pixel speckle.
- GPU default: near bushes are hard-edged cut-outs with holes. Mid bushes are thin and streaky.
- GPU with original plant flags: the dither speckle is gone. Most mid-distance bushes vanish from the frame. The near bush stays a hard, holed cut-out.
- Filtering off and original textures: no visible change on the bushes.
- Software, both settings: the worst speckle. Single-pixel dots cover every bush. The likely reason, not tested: with no texture filtering a sparse leaf alpha reads as dots.
- None of the port shots is solid.
- Dither is not the whole story. The leaf edge (mip levels, R94's lead) is not tested until B150.

## Note for B150

- Also sent to B150 as a plan note.
- The original's bushes look blended and soft, not hard cut-outs.
- Reading only level 0 may still give hard, holed edges. B150 may also need the original's blend (alphaRef 120 plus alpha blending) to match.
- With `--plants original`, most mid-distance bushes disappear at this pose. That is a separate difference and worth a look.

## Not verified

- A port shot with solid edges. That needs B150's code change, and this task only changes journal files.
- Only one pose, centre-e, was shot.
- No PCSX2 run and no GS dump. The original is T42's shot from 12-10.
- Plant brightness (B149) was not looked at.
