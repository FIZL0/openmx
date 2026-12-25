# V173 — auto release: nothing to release

No release made. Nothing has changed for players since v0.34.0 (published 2026-12-25 07:22 UTC, by V172). V173 was queued about 20 minutes later.

## What I checked (2026-12-25)

- The runner queued V173 because it went idle after T97 and T102 landed.
- `git diff --stat v0.34.0 origin/main`: only journal/, plan/ and RELEASE_NOTES.md. RELEASE_NOTES.md was emptied by tools/release.sh after the release.
- The commits since v0.34.0 are:
  - T97: the Windows graphics-card check now waits on a person.
  - T102: triage of the Try these by hand list.
  - V172's journal and plan lines.
- RELEASE_NOTES.md has no "- " lines.
- Cargo.toml says 0.34.0.
- `gh release view v0.34.0`: not a draft, 11 assets, Latest.

## Decision

- No bump to 0.34.1: it would be the same game under a new number, with empty notes. Same call as V171.
- The answer to B166 (taken by the runner after 3 days unanswered) was "No, keep 0.33.0 until something changes". The same holds for 0.34.0.
- Not blocked, unlike V172's first session. There is no open task to wait on. A blocked release task would stop the runner queuing the next automatic release.
- So the task's check (a new tag in `gh release view`) is not met, on purpose.

## Runner note

- I read the installed agent-runner code. When a release task lands and no release is published within 2 hours, it files a high-priority B task "Fix the release of ...".
- Expect one for V173, as B166 was for V171. It is a false alarm.
- The runner only skips an idle release by itself when CHANGELOG.md has an empty "## Unreleased" section. This project has no CHANGELOG.md; it uses RELEASE_NOTES.md.
- The fix belongs in agent-runner. Nothing was changed or filed there.

## Not verified

- none
