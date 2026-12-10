# T43: picture check of free09 ground paint, after B123

Result: the picture check agrees with T34. After B123 the port's software ground paint sits within about 5 px of the original's frame on the patch where paint shows. Before B123 it sat 17 to 19 px off there. The GPU ground, which players see by default, was not pictured and is still off until B147 lands.

## Answer

- The software ground paint now sits within 4 to 5 px of the original's frame on the right patch.
- Before B123 it was 17 to 19 px off there; B123 moved it by 13 to 14 px.
- The left patch is off by 7 to 9 px both before and after B123, so that part is not the paint turn (likely camera or projection).
- The GPU ground was not checked. It still turns by the exact angle.
- Picturing the GPU ground needs B147 first.

## What was done

- Ran the picture check that T34 skipped.
- Original frames: the save-state screenshots of T34's two poses.
  - `~/repos/openmx/context/t34/early/Screenshot.png`
  - `~/repos/openmx/context/t34/late/Screenshot.png`
  - Both are 640x480.
- Moments: `moment.py` found no vehicle, because it looks for actor type 4. In these states the player's bike is actor type 2.
  - New: `research/t43/actors.py` lists the actors.
  - Run with `--kind 2` to get the moment files.
  - Wrote `research/t43/early.txt` and `research/t43/late.txt`.
  - Bike at (4310, 208, 3317) and (4310, 208, 3320). Camera about 11 ft behind, 7 ft up, fov_v 69.0.
- Port frames: `target/release/openmx --track free09 --size 640x480 --moment ...`, software path.
  - `--track free09` is needed, or the shell thinks it was pointed at free06.
  - Drawn at 640x480. See the size note below.
- "Before" frames: made a temporary edit in `crates/game-render/src/splat.rs`.
  - Pass's turn set back to the exact `angle.sin_cos()`, as before B123.
  - Rebuilt release, shot both moments, then reverted the edit. `git status` shows `splat.rs` unchanged.
- New: `research/t43/ground_shift.py ORIGINAL PORT [--height 480]`.
  - Compares two ground patches beside the bike, grey and high-passed.
  - Prints the best shift within ±40 px and the correlation at that shift and at no shift.
  - Self test: original against itself gives (0, 0) and r 1.000.
- Pictures are in `~/repos/openmx/context/shots/t43/` (git-ignored):
  - `early-after480.png`, `early-before480.png`, `late-after480.png`, `late-before480.png`.
  - `late-pair.png`: original and port side by side, from `research/shots/side_by_side.py`.
  - `crops.png`: right ground patch at 2x, original | after B123 | before B123.

## Numbers

Best shift in px, with r at that shift and r at no shift.

- Early, right patch:
  - After B123: (-4, -1), r 0.380. At 0: r 0.346.
  - Before B123: (-17, -3), r 0.225. At 0: r 0.040.
- Late, right patch:
  - After B123: (-5, -1), r 0.374. At 0: r 0.339.
  - Before B123: (-19, -4), r 0.210. At 0: r -0.001.
- Left patch barely tells before from after:
  - Early: after (+7, -1), r 0.796; before (+7, -1), r 0.758.
  - Late: after (-9, 0), r 0.851; before (-8, 0), r 0.828.
  - Port after against port before: (0, 0), r 0.961. The left patch does not move with the turn.
  - The left patch is mostly shading that the turn does not move.
- The right patch is where the paint shows. The before-to-after move there is 13 px (early) and 14 px (late).
- Expected size: a rough estimate is bigger. The patch's ground is 12 to 31 ft ahead; 2.5 ft sideways at 20 ft is about 40 px. The 13 to 14 px measured is smaller. Not explained: the turn also moves the blotches along the view, and the soft blotches give a broad match peak. It shows the check sees the turn, not its exact size; T34's numbers are the exact measure.

## Size note

- The first port frame at the default 640x448 was about 7% wider across than the original's screenshot.
- Patches matched at shifts of +9 and -12 px on opposite sides, which is a zoom.
- PCSX2's 640x480 shows the game at 4:3. The port at 640x448 with the same vertical field of view gives about 89 degrees across instead of 85.
- Drawing the port at 640x480 fixes the comparison.
- This is about how pictures are compared. It is not a finding about the game.

## Not verified

- The GPU ground. `--moment` draws with the software renderer only. The GPU shader still turns by the exact angle. Left to B147, which needs a GPU moment shot.
- The 4-5 px left on the right patch after B123 is not explained. T34 put the software paint within 0.04 ft, so this is likely a camera or projection difference (for example horizontal field of view), not the paint. Not chased.
- The correlation is weak, about 0.35-0.4 on the right patch. The ground paint is soft blotches. The measure tells before from after, but it is not a fine measure.
- Only free09, and only these two near-identical poses.
- The port's ground is blurrier than the original's. The port frame shows the bike only, with no rider and no HUD.
