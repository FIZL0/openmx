# T107: SX04 race flashes against the original in PCSX2

Result: won the race, and the original's levels match the port's. Three differences found and fixed in the port: the stunt burst timing, AI riders' stunt bursts, and a rival's finish after the player's.

## What was fixed in the port

- A stunt now bursts the flashes as it starts, landed or not. The port waited for the landing.
- AI riders' stunts burst them too. They burst nothing before.
- The review found one case the first version missed: a backflip under a held trick, with MX vs. ATV's tricks off, scores and banks in one tick. It bursts now (unit test).
- A rival who finishes after the last player bursts nothing. The port burst for any top-three finish.

## What I did

- Task: win an SX04 race in the original (MX vs. ATV Unleashed, SLUS-21104, PCSX2). See whether the camera flashes in the race, at the finish and on stunt bursts come as often as in the port.
- How:
  - PCSX2 copy 9 on a private headless weston.
  - A uinput pad driven by `race.py`.
  - Every tick (30 Hz) read over PINE into a CSV.
  - Nothing written to game memory.
  - Four AI riders, 1 lap.
  - Save state 9 is the gate.
- Files:
  - `up.sh`, `k.sh`, `go.sh` and `race.sh` start the game and run the ride.
  - `race.py` rides or watches, and logs.
  - `bursts.py LOG.csv [-v]` lists the bursts.
  - `win.py` searches for a win by trying many rides from saved states.
  - `bikes.py` finds the bikes and cards in a RAM image.
  - `win.csv.gz` is the won race. 1st at 57.97 s.
  - `stunt.csv.gz` is the ride with the player's stunt.

## Original, measured

Each line gives the aim of the burst, the highest brightness read, and the most flashes lit in the three flash groups.

- Floor, 0.0025: mostly 1, 0 and 0 lit.
- AI rider's stunt: 0.03 / 0.0309 / 14, 9, 10.
- Finish in the top three (AI rider, or player in 2nd or 3rd): 0.04 / 0.0412 / 19, 12, 14.
- Player's win: 0.06 / 0.0619 / 28, 16, 19 (`win.csv` at 57.93 s).
- Player's stunt: 0.085 / 0.0877 / 40, 25, 29 (`stunt.csv` at 46.03 s).
  - The rider crashed 0.1 s later. It burst all the same.
- 4th and 5th place burst nothing.
- The tick after the player finishes, every rider still out is marked finished and bursts nothing. Six rides checked: win, w_1, w_6, w_7, w_17 and ride3.
- AI stunt bursts per race, over 31 rides: 2.2.
  - 0.9 of them fall in the first 8 s. Probably wheelies off the gate. That is inferred from the bike being on the ground.
  - 1.3 come later.

Code read: the stunt burst is the stunt run's Score listener (FUN_00519ab0). It fires when a stunt goes on the card.

## Port

- SX04 cannot be compared as a whole race. The port has no race file for it.
  - The log says: "race: no laps — tracks\SX04\SX04.tdf not found", and "no AI net".
  - So nobody finishes there, and the AI riders have no route.
- A temporary build put the MX vs. ATV flash groups on Unleashed's sx01, sx02 and sx03.
  - That gave 300 flashes in one group, and those tracks' own levels.
  - Headless races ran with `--race-bot --tricks mxvatv` and 5 riders.
  - That build's changes were not kept.
- AI stunt bursts up to the last finish: 1, 0, 2, 3, 2, 4, 0 and 2 in eight races. That is 1.8 a race, beside the original's 2.2.
  - Top three each burst. 4th and 5th burst none.
- With the rival fix in, a race the player won at 63.99 s had one burst at the player's finish. No burst for the rivals in 2nd and 3rd.
- Lit counts at SX04's own levels and pool sizes are held by unit tests in `crates/openmx/src/camera_flashes.rs`. 10 pass.

## What failed

- `win.py`'s first search asked for the lead at every leg's end. 90 tries, no win.
- Picking by the gap alone fell to 5th.
- 8 tries of 44 s, then 24 final sprints from the best. Best was 3rd.
- The win came by itself, on a whole-lap ride meant to catch a player's stunt.
- Pressing triangle gave no stunt in that ride. Circle gave one.

## Not verified

- A whole SX04 race in the port against the original. The port has no race file for it. Follow-up filed: F130.
- Split screen in the original. The port waits for every player to finish before rivals stop bursting. Only one-player races were seen.
- A player's finish with an AI rider's burst in the same tick. Not seen.
- That the bursts in the first 8 s are wheelies.
