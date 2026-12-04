# B66 — release check after V145

No fix needed. V145 chose not to release, on purpose, so no release could appear. Same false alarm as B64 and B65.

reproduced: no

Next: the runner's release check should skip a release task that ended with no version bump, and idle auto release should not queue a release when nothing changed since the last tag (agent-runner repo, not openmx).

## What I checked

- V145 (commit 4f337dd93) says "no release; nothing changed since v0.23.0". Since tag v0.23.0, main has only plan, journal and release-notes commits.
- `gh release view v0.23.0`: published 2026-12-04 14:23 UTC, still the latest.
- `gh run list`: no failed run; the pages run for the V145 merge succeeded. So there is no failure log to read.
- Releasing 0.23.1 with no player-facing change would be an empty release, so I did not make one.

## Not verified

- none
