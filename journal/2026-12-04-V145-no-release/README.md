# V145 — auto release: nothing to release

No release made. Nothing has changed for players since v0.23.0 (published 2026-12-04 14:23 UTC).

Next: set `auto_release` in runner.toml to `{ "every" = 20 }` (drop `"idle" = true`), or have agent-runner skip an idle release when nothing changed since the last tag. Each idle release here has been a no-op, followed by a false-alarm "release missing" B task (V143→B64, V144→B65, now V145).

## What I checked

- `git log v0.23.0..main`: only plan and journal commits (V144, B65, this task's plan line). No code, data or asset change.
- `git diff --stat v0.23.0 main` outside journal/ and plan/: only RELEASE_NOTES.md, emptied by tools/release.sh.
- RELEASE_NOTES.md has no "- " lines.
- `gh release view`: latest is v0.23.0. Cargo.toml says 0.23.0.

## Decision

- No bump to 0.23.1: it would ship the same build under a new number with empty notes.
- Did not change runner.toml myself: that is a run setting for the person to choose.

## Not verified

- none
