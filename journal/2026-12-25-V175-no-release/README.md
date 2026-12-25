# V175 — auto release: nothing to release

No release made. Nothing has changed for players since v0.34.0 (published 2026-12-25 07:22 UTC by V172).

## What I checked (2026-12-25)

- `git diff --stat v0.34.0..HEAD`: only journal/, plan/ and RELEASE_NOTES.md. RELEASE_NOTES.md was emptied by tools/release.sh after the release.
- After a fetch, origin/main had no commits beyond this branch's start, 428b35227.
- RELEASE_NOTES.md has no "- " lines.
- Cargo.toml says 0.34.0. There is no CHANGELOG.md in openmx.
- `gh release view v0.34.0`: not a draft, 11 assets. It is the latest.

## What queued it

- The release loop, described in journal/2026-12-25-B177-release-loop-filed/README.md.
- B177 left open whether the next idle release would be another false one. This one is.

## Decision

- No 0.34.1. It would be the same game under a new number, with empty notes. Same call as V171, V173 and V174.
- So the task's check (a new tag) is not met, on purpose.

## The loop

- About 2 hours after this lands, agent-runner may file another "Fix the release" task (RELEASE_WAIT in outcome_release.py).
- It is a false alarm. It should point at B177 and not make a release.
- The fix belongs in agent-runner. B177 already asks for it to be queued there.
- Nothing new was filed or asked.
- Blocking V175 until B177 is done was considered and rejected. An open blocked release task also stops the automatic release after every 20 landed tasks (runner.toml: every = 20, idle = true), so real releases would stop too.

## Not verified

- That blocking behaviour. It was read from agent-runner's autorelease.py, not run.
