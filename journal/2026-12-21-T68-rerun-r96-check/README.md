# T68: re-run the R96 check (research/t52 shoot.sh + compare.sh)

## Answer

- The check passes now that B156 has landed.
- A world's disc map (free09 in world_mxu_free) in software shows its paint blotches, like free09 alone in software.

## What was done

- First session: B156 was not on main yet. The task was blocked with `--after B156`. The run reopened it once B156 merged.
- Built release with `cargo build --release -p openmx`, on a branch that holds B156's merge (a36eb16b7).
- Ran `./kit display sh research/t52/shoot.sh <scratch dir>`. That is 8 frames: early/late × world/alone × gpu/sw.
- Ran `research/t52/compare.sh <scratch dir>`.
- Also ran `research/t43/ground_shift.py --height 480` on alone-sw against world-sw. This is the R96/B156 check itself.
- Raw output is in `compare.txt` in this folder.
- Looked at early-world-sw.png beside early-alone-sw.png. Both show brown blotches on olive ground. The world one is not plain any more.

## Result (numbers)

- Pass mark: B156's brief asks for r "well above 0.1" on the right patch, world software against alone software.
- All r values below are at shift (0, 0).
- World software against alone software, right patch: r 0.939 (early), 0.932 (late). This is the last block of compare.txt.
  - B156 measured 0.073 / 0.105 before the fix.
  - Left patch: 0.989 / 0.993.
- Against the original's frame, right patch:
  - World software: 0.289 / 0.312.
  - Alone software: 0.289 / 0.304.
  - Same as alone.
- World GPU is unchanged from B156's numbers before and after its fix.
  - Against the original: 0.717 / 0.709.
  - Against alone GPU: 0.989 / 0.987.
- Every number matches B156's `journal/2026-12-21-B156-software-world-sharp-paint/compare-after.txt` exactly.

## Not verified

- Only free09 in world_mxu_free, at T52's two poses (as B156).
- Frames were kept in a scratch folder, not in the journal.
