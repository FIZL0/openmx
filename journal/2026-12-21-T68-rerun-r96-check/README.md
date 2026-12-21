# T68: re-run the R96 check (research/t52 shoot.sh + compare.sh)

- The check only means something once B156 (software renderer runs the tile's
  sharp splat in worlds) has landed. R96 found the cause and filed B156.
- B156 is still open, and `git log main --grep=B156` shows only the R96 commits,
  so the fix is not on main.
- Re-running shoot.sh/compare.sh now would just repeat R96's result (r ≈ 0.1).
- Blocked with `--after B156`; the run reopens this task when B156 merges.

**Not verified**

- The check itself: waits on B156 landing.
