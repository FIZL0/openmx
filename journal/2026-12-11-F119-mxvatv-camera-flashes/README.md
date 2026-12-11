# F119: MX vs. ATV's camera flashes light in batches, like Unleashed's

Result: ported. Not yet checked against the original in PCSX2.

B148 hid MX vs. ATV's numbered camera flashes, because they whitened the crowd. F119 puts them back, but lit the way the original lights them.

## What was asked

- Find how MX vs. ATV lights its camera flashes in a race.
- Light them the same way V127 does Unleashed's flashes.

## What MX vs. ATV does

- Each track's activity file (.aty) lists flash groups: `NumFlashGroups`.
- The disc gives 3 groups on every track that has flashes. That is FS01-08, MC06-08 and SX01-18.
- Each group gets its own flash object. The object ticks in a race and in a free ride alike.
- Each group has a floor, the `ConstantFlashPercent` from the track's .toy file. On SX04 it is 0.0025.
- Each group's pool starts with room for 500 flashes and grows past that (FUN_0051b040), so it holds all of the scene's `cameraflash01`, `cameraflash02`, `cameraflash03` props.
- Every 0.18 s, the object lights a random batch from its pool. The rule is the same as Unleashed's.
- A race card in places 1 to 3 at the finish bursts every group:
  - Player in 1st: `PlayerWinBurstPercent`. SX04: 0.06.
  - Anyone else: `AIFinishBurstPercent`. SX04: 0.04.
- A scored stunt bursts every group:
  - Player: `PlayerStuntBurstPercent`. SX04: 0.085.
  - AI: `AIStuntWinBurstPercent`. SX04: 0.03.
- A burst lasts `BurstDuration`, 2.0 s on SX04. Its rate is over half that length. It is the same as Unleashed's race-over burst.
- Defaults if the .toy file leaves a key out: BurstDuration 2.0, PlayerWin 0.4, PlayerStunt 0.4, AIFinish 0.3, AIStuntWin 0.3, Constant 0.1.

## What the port does now

- `crates/openmx/src/camera_flashes.rs` takes the numbered flashes out of the standing scene.
- It builds one `CameraFlashes` per group. That is the same object Unleashed uses.
- The group count comes from the highest flash number in the scene. Mods made from the disc have no .aty, so this is the only source. On the disc the two agree.
- It reads the levels from the .toy file, with the defaults above.
- Each simulated tick it updates each group on its own random number generator.
- It bursts on the race finish and on the player's landed trick.
- It draws lit flashes on the GPU, faded. It draws them on the software renderer solid, as V127 does.
- `crates/openmx/src/main/ride.rs` calls it in place of B148's hide step.
- It prints `stadium: 4652 camera flashes in 3 groups, floor 0.0025` on SX04.

## How I checked

- Unit tests in the `camera_flashes` module: 6 pass.
  - The levels are read with the defaults.
  - An SX04-sized scene lights 4, 3 and 3 flashes per batch, 10 in all.
  - A new batch comes every sixth tick at 30 ticks a second, so 10 batches in 2 s.
  - A player win lifts group 1 to about 6% of its pool, 80 to 120 lit. Then it falls back to 4, 3 and 3.
  - A 4th place does not burst.
- Headless port shots of SX04 frames 39 and 46, from the same pose.
  - The difference image `sx04-frames-39-vs-46-diff.png` shows a handful of bright points in the stands changing. Those are the lit flashes.

## Tools left in the folder

- `resdump/`: a small Rust crate with its own workspace. It uses the game-sim crate as a path dependency.
  - Lists the members of a .res file.
  - Lists the MXVSATV.PSR members that hold given offsets.
  - Prints one loose PSR member.
  - `--aty` lists every .aty's `NumFlashGroups`.
  - Build it with a `CARGO_TARGET_DIR` outside the worktree.
- `sx04-frames-39-vs-46-diff.png`: the difference image above.

## Not verified

- The original was not run. No SX04 race was watched in PCSX2, and no lit counts were read from its RAM.
  - Why: the rate comes straight from the decomp's code and the track's own numbers. Running copy 9 to an SX04 race was not done in this session.
  - Needs a person or a PCSX2 run.
  - F119a ran it: the original loads only every 4th flash, so SX04 lights 1, 0 and 0 a batch, not 4, 3 and 3. Fixed there.
- AI stunt bursts are not wired. The port's AI riders raise no landed-trick event.
  - Why: there is no such event for them in the port yet.
- The "landed" trick event stands in for the original's scored-stunt event. They may differ for tricks that score nothing.
  - Why: the original's exact trigger for a stunt burst is not checked against the port's event.
- The original has an extra condition on finish bursts: activity +0x390 must be 0. It is unknown, so the port ignores it.
  - Why: its meaning is unknown.
- Scene name search is assumed to be case-insensitive.
  - Why: assumed, not checked.
- The port's random number generator is seeded with a fixed value. The original seeds from the clock.
  - Why: so which flashes light differs between runs. The rate is the same.
- The software renderer draws lit flashes solid, not faded. This is the same as V127.
  - Why: this is V127's behaviour, not checked against the original.
