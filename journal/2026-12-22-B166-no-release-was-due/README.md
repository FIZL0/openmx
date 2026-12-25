# B166 — no release after V171: none was due

The runner filed B166 because no release appeared after V171 (auto release, idle) merged. No release was due, so nothing failed.

## What I checked (2026-12-22)

- `gh release list`: latest is v0.33.0 (2026-12-22 04:18 UTC). It is not a draft.
- `gh run list`: no failed workflow. The pages run for the V171 merge succeeded.
- `gh run view --log-failed`: nothing to show, so there is no failure log to read.
- `git log v0.33.0..main`: only T91 (journal and test shots), T92 (plan triage), plan lines, and the V170 and V171 journals.
- Cargo.toml says 0.33.0. RELEASE_NOTES.md has no entries.

## Cause

- V171 chose not to release on purpose. See journal/2026-12-21-V171-no-release.
- Nothing changed for players, so there was nothing to ship.
- The release did not fail. The follow-up's premise is wrong.

## Reproduced

- "No release appeared" is true: `gh release list` shows v0.33.0 as latest.
- It is by design, not a broken workflow.

## Decision

- No bump to 0.33.1 without a person's say.
- A 0.33.1 would ship the same build under a new number with empty notes. Same call as V144–V146 and V171.
- Blocked with a DECIDE asking whether to publish 0.33.1 anyway.

## Runner note

- The runner treats a release task that ends with "no release" as a failed release. It then files a fix task.
- That behaviour is in agent-runner, not in this repo.

## Second session (2026-12-25)

- The person did not answer the DECIDE. After 3 days the runner took the recommended answer: "No, keep 0.33.0 until something changes".
- Checked on main, before any fix:
  - `gh release list`: v0.33.0 (2026-12-22 04:18 UTC) is still latest. So "no release appeared after V171" still reproduces as reported.
  - That is not a failure. V171 made no release on purpose.
  - `gh run list`: no failed run in the last 10. Only pages runs, which succeeded or were cancelled.
- Something has changed. `git log v0.33.0..main` now has player-facing work, landed 12-22 and 12-23:
  - F125: Windows writes openmx-log.txt.
  - B167, B171 and B171a: races on slow PCs and with no graphics card.
  - B173: the no-graphics-card notice stays 12 s.
  - B169: online races on a slow PC.
  - B170: arrow keys work on Windows.
  - B172: the game window takes the keyboard after the disc picker.
  - B168 and B174: the user name is kept out of the log and of the builds.
- So a release is due under the answer's own condition.
- V172 is that release. It is queued and waits only on B166. It reopens when B166 lands.
- B166 does not publish itself, so two tasks do not make the same release.
- RELEASE_NOTES.md still has no bullets. None of those tasks added one.
- V172 has to write them, as V170 did for 0.33.0. Without bullets, tools/release.sh falls back to commit subjects.
- No code changed in B166.

## Not verified

- none
