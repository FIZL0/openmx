# T59: T54's skipped flare size check (Glamis nat03)

## Task

- Run the check T54 skipped: flare size pixel compare vs. the software-render original (T54 said: open as R92).

## Result

- Already done by R92, which has landed on main: `journal/2026-12-10-R92-flare-port-vs-software-original/README.md`.
- R92 pixel-compared the port's flare with the original on PCSX2's software renderer at four poses (start, live, sun-edge, sun-low), by ring round the sun.
  - Size: the port's flare is about 6 % too big (flareScreenSize 250 vs. about 235). Inside pose-to-pose scatter; left as is.
  - Strength: the port is about 1.64 times too dim.
  - Place: within 3 px.
- The fix for the strength gap is F118 (done): the flare gain in `crates/game-render/src/sun_flare.rs`.

## What was done

- Read T54's journal, R92's journal and the plan entries for R92 and F118.
- No new shots: shooting again would repeat R92's measured numbers on the same copy and state.

**Not verified**: none for this task. The size numbers are R92's; they were not measured again here.
