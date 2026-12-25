# V174 — auto release: nothing to release

No release made. Nothing has changed for players since v0.34.0 (published 2026-12-25 07:22 UTC by V172).

## What I checked (2026-12-25)

- `git diff --stat v0.34.0..origin/main`: only journal/, plan/ and RELEASE_NOTES.md. RELEASE_NOTES.md was emptied by tools/release.sh after the release.
- Commits since v0.34.0: T97, T102, V173, B175, and plan lines.
- RELEASE_NOTES.md has no "- " lines.
- Cargo.toml says 0.34.0.
- `gh release view v0.34.0`: not a draft, 11 assets.

## What queued it

- The runner went idle after V173 and B175 landed (commit 3791780eb, "Plan: V174, auto release (idle)").
- V173 and B175 changed only the journal and plan.

## Decision

- No 0.34.1. It would be the same game under a new number, with empty notes. Same call as V171 and V173.
- So the task's check (a new tag) is not met, on purpose.
- Not blocked. There is no open task or person to wait on.

## The loop

- A no-release task lands. The runner can then file a "Fix the release" task (B175 came after V173).
- Then an idle release is queued again. Expect another.
- The fix belongs in agent-runner: let a release task end as "nothing to release", or read RELEASE_NOTES.md.
- Nothing was changed or filed there.
- The cause inside agent-runner comes from the V173 journal. I did not re-check it in this session.

## Not verified

- That runner rule, as said above. Nothing else.
