# 1 — R44 waits on R46a

Task R44, reopened after R46 landed. 2026-12-27.

## What I did

- Read the branch task/R46a, which was in the merge queue. It already does R44's remaining work:
  - it ticks R44 and R46a;
  - its journals (`2026-12-27-r44-atv-rand-state`, `2026-12-27-r46a-atv-voice-table`) say the callers
    with the recorded voice table do not match race-jump, and laying rand()'s recorded state does;
  - it files T110 to land that and drop `RNG_LAG`.
- Ran nothing, changed no code and filed no follow-up, so as not to do the same work twice.
- R44 waits on R46a. If R46a merges, nothing is left for R44. If it does not, R44 is still open: start
  from that branch.

## Not verified

- R46a's results: read from its journals, not rerun.
