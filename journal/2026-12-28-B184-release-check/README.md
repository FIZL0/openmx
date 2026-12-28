# B184 — no release was missed after V178; the false alarm is fixed here

No release was missed after V178. 0.36.0 is out and current. The false alarm that filed this task is now fixed in this repo.

## What I checked (2026-12-28)

- `gh release view v0.36.0`: published 07:24 UTC, not a draft, Latest, 11 assets all uploaded.
- openmx.dev/version.txt reads `v0.36.0 c9bb713`.
- `gh run list --status failure`: newest failed run is a pages run from 2026-12-08. There is no failure log to read.
- V178's own pages run 52256434533 passed.
- `git diff v0.36.0..HEAD` over crates, web, tools, Cargo.toml, Cargo.lock and .github: only two files in crates/game-sim/tests (T110).
- RELEASE_NOTES.md has no bullets.
- V178 chose no release on purpose. See journal/2026-12-28-V178-no-release.

## Decision

- No 0.36.1. It would ship the same game under a new number with empty notes.
- So the task's "publish the release" is not done, on purpose.

## Cause

- agent-runner files a "Fix the release" task when a release task lands and no GitHub release appears within 2 hours.
- It cannot tell "nothing to release" from "failed".
- The fix task lands a journal, which counts as landed work. So the next idle release gets queued. That is a loop: B166, B175, B176, B177.
- B177 (agent-runner 0.140.3) thought the fix could only be made in agent-runner.
- The installed 0.153.2 still has the loop. B177's loop_repro.py still fails all three checks.
- But 0.153.2 has a `[run] release_check` setting: a command that says whether the release is settled.

## Before the fix (fails on main)

- journal/2026-12-28-B184-release-check/v178_check.py runs the installed agent-runner's release check on V178's real finish time.
- With main's runner.toml it files one task: "Fix the release of Release (V178): no release appeared after the merge. ..." That is the false alarm.

## Fix

- New tools/release-check.sh, set as `release_check` in runner.toml.
- It says settled when either:
  - a GitHub release came out since the task, or
  - nothing players get changed between the latest release and the moment the release task finished.
- Otherwise it says "not yet". After 2 hours the fix task is still filed.
- No answer from GitHub counts as "not yet".
- Anything not on its short list of never-shipped paths (journal, plan, research, docs, tests, ...) counts as shipped.
- Tests: crates/openmx/tests/release_check.rs, 4 tests, pass. They run in the gate.
- The first version of the test did not compile (a borrowed temporary). Fixed.

## After the fix

- The same script, with this branch's runner.toml, files nothing.
- A truly missed release is still caught. With a stand-in `gh` that says 0.35.0 is latest, V177's finish time gives "not yet".

## Left alone

- `idle = true` in runner.toml. That is B178's open question to a person.
- An idle release that finds nothing may still be queued once after a journal-only task lands. It no longer files a fix task, so the loop ends there.
- The agent-runner side (B177) is still open.

## Not verified

- The setting in the live runner. It takes effect once this lands on main.
- The check script replaced the main checkout's folder with this worktree and only printed what it would file. It did not file anything.
- Whether the running runner picks up the new setting without a restart.
