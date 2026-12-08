# V156 — no release; nothing changed since v0.29.0

No release made. Since tag v0.29.0 main has only plan and journal commits (V155's close, B117's close with its journal, V156's queueing) and the emptying of RELEASE_NOTES.md after 0.29.0. RELEASE_NOTES.md is empty, so 0.29.1 would be an empty release. Same as V144–V150.

## What I checked

- `git log v0.29.0..HEAD`: only plan, journal and release-notes commits.
- `git diff --stat v0.29.0..HEAD` outside plan/ and journal/: only RELEASE_NOTES.md (2 lines removed).
- Cargo.toml version is 0.29.0, and v0.29.0 is published (V155's journal: 11 assets).
- No CHANGELOG.md here; player notes live in RELEASE_NOTES.md.

## Not verified

- none
