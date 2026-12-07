# B105: the 0.26.0 release was there all along (runner false alarm)

The runner filed B105 saying "no release appeared after the merge" of V152 (release openMX 0.26.0). The release is published and fine. Nothing in openMX was broken; the runner's check looked in the wrong time window.

Next: agent-runner's release check (`agent_runner/outcome.py`, `gh_release`) should also accept a release whose tag matches the version that landed, or count from when the V task started, not from its merge.

## What I found

- `gh release view v0.26.0`: published 2026-12-07T02:04:39Z, not a draft, 11 assets.
- `pages.yml` release run for v0.26.0 (run 47733128353) passed.
- No failed workflow run since V152: `gh run list --status failure` shows the last failures are from 2026-12-05.
- `Cargo.toml` is at 0.26.0. Tag `v0.26.0` points at "Release v0.26.0" (046865d91).
- V152 published the release mid-task with `tools/release.sh` at 02:04Z. Its session ended, and the runner merged it at 03:53Z (22:53 local).
- The runner's `gh_release` check (in agent-runner's `outcome.py`) counts only a release published no earlier than 5 minutes before the merge. 02:04Z is about 1h49m before 03:53Z, so it said "pending". After its 2 hour wait, it filed B105.
- Reproduced: same inputs, same false "no release" answer.
- There was no failure log to read: `gh run view --log-failed` had no failed release run.

## What I changed

- Nothing in openMX code.
- agent-runner is an installed tool, not this repo, so it was not changed here.

**Reproduced**: yes (the false alarm, from the release time vs. the merge time). There was no failing release to reproduce.

**Not verified**: none.
