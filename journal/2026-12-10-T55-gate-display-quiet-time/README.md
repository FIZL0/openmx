# T55: the display's time cost on a quiet machine

## Summary

- T49 skipped a time compare of the full gate on a quiet machine.
- A full quiet-machine gate pair needs about 2 h with no other slots. The machine never stayed quiet that long.
- So T55 timed only the 8 test binaries that can open a window, plain vs. through `./kit display`.
- Result: the display adds about 6 s per full gate, out of about 50 min (about 0.2 %), all from `original_mode` and `disc_browser`.
- Verdict: keep the display gate.

## What I did

- Built the tests first with `cargo test --no-run`.
- Timed 8 binaries, plain and through `./kit display`, 3 rounds in one run and 2 in a quieter run.
  - openmx: `original_mode`
  - openmx: `disc_browser`, `menu`, `player_start`, `web`, `netplay_browser`
  - game-render: `ground_tree`, `ground_mesh_band`
- Each round alternated which mode went first, so load swings hit both sides alike.
- Scripts in this folder:
  - `ab_window_tests.sh`: runs the timings and prints CSV.
  - `wait_quiet.sh`: waits until the 1-min load drops under a limit.
- Raw data:
  - `ab.csv`: 3 rounds, load 10-100. Round 1 is polluted by a cold cache.
  - `ab_quiet.csv`: 2 rounds, started when load dipped to 5.6. Round 1 ran at load 5-13. Round 2 ran at 13-48 as other gates came back.

## Measurements

Seconds, plain → display. Wall time of `cargo test -q -p X --test Y`, including cargo startup. The ranges leave out the cold round 1 of `ab.csv` (load ~90-100, first runs after the build: e.g. `original_mode` 7.5 → 17.5, `ground_tree` plain 37 s).

- `original_mode`: 1.2-1.4 → 3.4-4.1 in every warm run. A GPU window opens and draws, about +2.5 s.
- `disc_browser`: 0.2 → 3.6-3.7 in every warm run. It skips without a display and runs with one, about +3.5 s.
- `player_start`: 0.2-0.5 → 0.4-1.0.
- `ground_tree`: about 1 → about 1-2.
- `menu`: about 10-11 both. Up to 19 under load.
- `ground_mesh_band`: 25-33 both in calmer rounds. 47-59 when load was 35-48, either mode. No display cost beyond noise.
- `web` and `netplay_browser` (headless chromium):
  - Whichever mode ran first in a pair was about 35-45 s slower.
  - Plain first: web 86 vs 53, netplay 78 vs 41.
  - Display first: web 80 vs 47, netplay 78 vs 42.
  - This is a warm-up effect of chromium, not the display. Averaged over both orders, the display is no slower.
  - One outlier: web through the display took 325 s in quiet round 2, while load climbed to 48.
- Sum over all 8 binaries, per gate. Rounds 2 and 3 of `ab.csv` were used, one in each order:
  - Display: 186 s per gate.
  - Plain: 182 s per gate.
  - That +4.6 s net is inside the noise: the chromium order effect swings each round by tens of seconds, and `ground_mesh_band` hit a load spike (47 vs 30).
  - The steady part is the two GPU-window tests: about +6 s per gate (`original_mode` +2.5, `disc_browser` +3.5). That is about 0.2 % of a 50-min gate. T49 estimated 5-15 s.

## Verdict

- Keep the display gate.
- The display's time cost is a few seconds per gate. It sits in the two tests that open a GPU window, `original_mode` and `disc_browser`.
- A full quiet-machine gate compare would not show anything this does not.
  - Other slots' load moved the whole gate by about 10 min in T49.
  - That is about 100 times the display's cost.

## Not verified

- The full gate compare on a quiet machine.
  - It needs about 2 h with no other slots.
  - The quietest window lasted about a minute before load rose to 10+ again.
  - An unattended task cannot stop the other slots.
- Side finding, not followed up: the chromium test binaries run about 40 s faster right after another chromium test binary has run.

## How to reproduce

- From the repo root:

```
cargo test --no-run
journal/2026-12-10-T55-gate-display-quiet-time/wait_quiet.sh 6 1800 && journal/2026-12-10-T55-gate-display-quiet-time/ab_window_tests.sh 2 > new.csv
```

- `wait_quiet.sh 6 1800` waits up to 30 min for the 1-min load to drop under 6.
