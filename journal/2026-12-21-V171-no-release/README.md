# V171 — auto release: nothing to release

No release made. Nothing has changed for players since v0.33.0 (published 2026-12-22 04:18 UTC, by V170).

## What I checked

- `git log v0.33.0..HEAD`: only T91 (a test journal: four-player web software shot vs WebGL2, journal files only), T92 (plan triage), plan lines and V170's journal.
- `git diff --stat v0.33.0 HEAD` outside journal/ and plan/: only RELEASE_NOTES.md, emptied by tools/release.sh after v0.33.0.
- RELEASE_NOTES.md has no "- " lines.
- `gh release view`: latest is v0.33.0, not a draft. Cargo.toml says 0.33.0.

## Decision

- No bump to 0.33.1: it would ship the same build under a new number with empty notes. Same call as V144–V146.
- Did not change runner.toml (`auto_release` "idle" = true queues these): a run setting is the person's choice.

## Not verified

- none
