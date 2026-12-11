# T56: a port shot of Glamis (nat03) plants with solid edges

Result: done. After B153 the GPU renderer draws the Glamis bushes with solid edges. The software renderer still speckles them (filed B157).

## Third run (after B153, 12-11)

- Main at 6cb34979d (0.30.0), which has B153: ATV plants test alpha at 64, not 120.
- Release built from this worktree. Same `shoot.sh`, same pose, run under `./kit display`.
- Picture: `centre-e-hill-bushes-after-b153-3x.jpg`. Crop x 260-460, y 180-310, 3x nearest-neighbour.
- Left to right: the original (T42's shot), GPU default, GPU with `--plants original --foliage original`, software default, software with the original plant flags.
- Seen: both GPU shots now draw both hill bushes filled, with solid edges. No holes. Next to the after-B150 picture, the change is clear.
- Seen: the GPU bushes are still a bit harder-edged and paler than the original's soft olive blobs. Brightness is B149's area; edge softness may be blending.
- Seen: software, both settings, still speckles into single-pixel dots. Filed B157 (low).
- So the check passes on the GPU renderer, the default.

## Second run (after B150, 12-11)

- Main at 520380cd8, which has B150 and B151. Release built from this worktree. Same `shoot.sh`, same pose and five variants.
- Picture: `centre-e-hill-bushes-after-b150-3x.jpg`. Crop x 260-460, y 180-310, 3x nearest-neighbour.
- Left to right: the original (T42's shot), GPU default, GPU with `--plants original --foliage original`, software with the same flags.
- Seen: GPU with the original plant flags now draws both hill bushes. Before B150 they were gone.
- Seen: GPU default looks about the same as it.
- Seen: on both GPU shots the bush edges are still hard and holed. Software still speckles worst.
- Seen: the original's bushes are filled, soft olive blobs.
- So no port setting gives solid edges yet.
- Why: R97 (`journal/2026-12-11-R97-glamis-alpha-test-default`) found that MX vs. ATV's default for a missing `alphaTestOnOff` is test off.
- The port uses MX Unleashed's default instead: test on, cutoff 242. That drops the soft leaf texels.
- R97's hand-edited `.psm` with `alphaTestOnOff = 0` gave filled bushes like the original's.
- Next: B153 makes that default per game. This task waits on it (`--after B153`).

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

## What was seen (first run, before B150)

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
- Second run: a port shot with solid edges still not taken; it needs B153's code change.
- Third run: solid edges seen on GPU only. Software still speckles (B157). The small remaining look gap (paler, harder edges than the original) is judged by eye only, from one pose.
