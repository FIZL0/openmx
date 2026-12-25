# B175 — no release after V173: none was due

The runner filed B175 because no release appeared after V173 (auto release, idle) merged. No release was due, so nothing failed.

## What I checked (2026-12-25)

- `gh release list`: latest is v0.34.0 (2026-12-25 07:22 UTC). It is not a draft and has 11 assets.
- `gh run list --status failure`: newest failed run is a pages run from 2026-12-08, long before V173. There is no failure log to read.
- The pages run for the V173 merge succeeded.
- `git diff v0.34.0 origin/main` outside journal/ and plan/: only RELEASE_NOTES.md, emptied by tools/release.sh after the release.
- RELEASE_NOTES.md has no bullets. Cargo.toml says 0.34.0.

## Cause

- V173 chose not to release on purpose. See journal/2026-12-25-V173-no-release.
- That journal predicted this false alarm.

## Reproduced

- "No release appeared after V173" is true on main, before any fix: `gh release list` shows v0.34.0 as latest.
- It is by design, not a broken workflow.
- It still shows v0.34.0 after this task. No new tag exists to compare against.

## Decision

- No 0.34.1. It would ship the same game under a new number with empty notes.
- The B166 question about 0.33.0 went unanswered for 3 days. The runner then took the recommended answer: keep 0.33.0 until something changes.
- The same reasoning applies here. That was the runner's answer, not a person's reply, so this is not asked again.
- No code changed.

## Stopping the repeat

- Same false alarm as B166 after V171.
- The runner files a fix task when a release task lands with no release within 2 hours.
- It skips an idle release only when CHANGELOG.md has an empty Unreleased section. This project uses RELEASE_NOTES.md instead.
- The fix belongs in agent-runner: let a release task end as "nothing to release", or read RELEASE_NOTES.md.
- Nothing was changed or filed there, since it is another project.

## Not verified

- The runner's rule above is taken from V173's journal. I did not re-check it or re-read the agent-runner code in this session.
