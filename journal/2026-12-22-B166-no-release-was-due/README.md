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

## Not verified

- none
