# V146 — auto release: nothing to release

No release made. Nothing has changed for players since v0.23.0 (published 2026-12-04 14:23 UTC).

Next: drop `"idle" = true` from `auto_release` in runner.toml, or have agent-runner skip an idle release when nothing changed since the last tag. This is the fourth no-op idle release in a row (V143 shipped 0.23.0; V144, V145, V146 had nothing), each followed by a false "release missing" B task.

## What I checked

- `git log v0.23.0..main`: only plan and journal commits (V145, B66, this task's plan line).
- `git diff --stat v0.23.0 main` outside journal/ and plan/: only RELEASE_NOTES.md, emptied by tools/release.sh.
- RELEASE_NOTES.md has no "- " lines.
- `gh release view`: latest is v0.23.0. Cargo.toml says 0.23.0.

## Decision

- No bump to 0.23.1: it would ship the same build under a new number with empty notes.
- Did not change runner.toml: a run setting is the person's choice.

## Not verified

- none
