# F123: land what R102 wrote beyond its findings (wip/R102)

## What wip/R102 holds beyond task/R102

- `git diff task/R102 wip/R102` is one file: `progress/mxvatv_fs02/1P.progress` (2 lines).
- No code. R102 changed no source: its journal says the clamp fix is a separate bug task (B163), and
  its scripts (`rings.py`, `moon_rings.py`, `fs02.poses`) are already on task/R102, with the journal.

## The file

- It is the shell's free-ride progress save (`crates/openmx/src/track_progress.rs`, P349), written
  when R102 rode Austin FMX from its worktree.
- Its record is the fresh one (`track_progress::fresh`): 0x30 bytes, only 0x20 (first hit place)
  and 0x25 (first run place) set to 1. So it holds nothing a ride unlocked; the shell writes the same
  bytes on any first ride of the track.
- No test reads `progress/` (grep of the crates' tests, kit and scripts).

## Decision: not landed

- The task said "check it and merge it, or redo it". Checked: it is a side effect of a ride, not
  research code, and carries nothing. Landing it would only add one more accidental save.
- 27 such files are already tracked from other tasks' rides. Filed C50 (low): ignore `/progress/`
  and untrack them.
- So this branch lands only this journal.

## Not verified

- none. (B163, the clamp fix R102 names, is queued in the plan; this task did not touch it.)
