# V172 — auto release: nothing to release, waits on B166

No release made. Nothing changed for players since v0.33.0.

## What I checked (2026-12-22)

- `git log v0.33.0..main`: only T91 (test journal and shots), T92 (plan triage), plan lines, and the V170, V171 and B166 journals.
- RELEASE_NOTES.md has no "- " lines. Cargo.toml says 0.33.0.
- `gh release view`: latest is v0.33.0, published 2026-12-22 04:18 UTC, not a draft.

## Decision

- No bump to 0.33.1. Same call as V171 and B166.
- B166 already asks the person whether to publish 0.33.1 anyway. Ending V172 as "no release" again would make the runner file another B task for the same question.
- So V172 waits on B166 (`--after B166`). When B166 lands, V172 reopens and releases if anything is new by then.

## Not verified

- none
