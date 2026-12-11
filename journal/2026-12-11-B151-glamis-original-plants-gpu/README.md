# B151: Glamis original plants drop hill bushes on the GPU

Result: already fixed on main by B150 (commit e5e5aac9d, "Glamis' bushes read their full-size texture on the GPU"). No code change in B151. This folder is the journal only.

## What was done

- Built the openmx release from this worktree (main at 52dabed1b).
- Shot centre-e with `shoot.sh` in this folder. Pose 2880,459.7345,2880,-90,-8,85, 640x480. Same flags as T56.
- Reproduced the bug by backing out B150 locally:
  - Made `full_size_only` in `crates/game-render/src/gpu/mips.rs` return false, which is B150's switch.
  - Rebuilt and shot again.
  - Restored the file. No diff is left.
- Picture in this folder: `centre-e-hill-bushes-3x.jpg`. Left to right:
  - The original. T42's shot, `~/repos/openmx-mods/out/accuracy/nat03-2026-12-10/centre-e.original.png`.
  - GPU with the original plant flags and B150 backed out. Both hill bushes are gone, with a few stray dots. This is the bug, as T56 saw it. It stands in for T56's commit (257513e92); that commit was not re-shot.
  - GPU with the original plant flags on today's main. Both hill bushes are drawn, in about the same place as the original's. The two cameras do not line up exactly: the hill's outline differs a little.
  - Software with the original plant flags. Both are drawn, but speckled.
  - Crop x 260-460, y 180-310, 3x nearest-neighbour.

## What was seen

- With B150 backed out, the GPU drops both mid-distance bushes on the hill.
- On today's main, the GPU draws them where the original does.
- Software kept them all along.

## Why

- Glamis' bush material (`nat03eco.psm`) names no mip levels. The original reads it at full size only.
- Before B150, the GPU read made-up smaller levels, picked by the pixel's footprint. Their averaged alpha fell under the material's alpha test. A mid-distance bush then drew almost nothing.
- Software reads the nearest full-size texel, so it kept the bushes.
- B150 reads only the full size for a material like this.
- B150's test `crates/game-render/tests/full_size_leaves.rs` already guards this. No new test was added.

## Still different (not this task)

- The port's bushes are hard-edged, with holes and speckle. The original's are soft and filled. See R97 and T56's note.
- GPU default bushes now look much like GPU original plant flags.

## Not verified

- Only one pose, centre-e, was shot.
- No new PCSX2 run. The original picture is T42's shot from 12-10.
- No new automated test for this scene. It needs the game files, which the gate does not have. B150's unit test covers the cause.
