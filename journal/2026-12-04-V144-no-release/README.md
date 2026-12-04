# V144 — auto release: nothing to release

No release made. Nothing has changed for players since v0.23.0, which went out earlier today.

Next: none; the next release task should run once a product change lands.

## What I checked

- `git log v0.23.0..main`: only plan, journal and release-notes commits (V143 plan tick, B64's release-check journal, the V144 plan line). No code, data or asset change.
- `git diff --stat v0.23.0 main`: RELEASE_NOTES.md (emptied by tools/release.sh), two journals, plan/DONE.md, plan/TODO.md.
- RELEASE_NOTES.md holds no "- " lines, so there is nothing to tell players.
- `gh release view`: latest is v0.23.0, published 2026-12-04 14:23 UTC. Cargo.toml says 0.23.0.

## Decision

- Did not bump to 0.23.1. A release with no change would ship the same build under a new number and send players an empty update.
- This project keeps RELEASE_NOTES.md and publishes with tools/release.sh, not a CHANGELOG.md and a tag-triggered workflow, as B64 found.

## Not verified

- none
