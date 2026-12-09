# V158 — no release; nothing for players since v0.29.0

No release made. Since V157 only B126's journal and plan commits landed. Outside plan/ and journal/, `git diff --stat v0.29.0..HEAD` still shows only B125's release-site deploy fix (pages.yml, player_build.rs) and the emptied RELEASE_NOTES.md. RELEASE_NOTES.md is empty, so 0.29.1 would be an empty release. Same call as V156 and V157.

## What I checked

- `git log v0.29.0..main`: no game changes.
- RELEASE_NOTES.md holds only its header comment.
- Cargo.toml version is 0.29.0; `gh release view v0.29.0` shows the tag, published 2026-12-08.
- No CHANGELOG.md here; player notes live in RELEASE_NOTES.md.

## Not verified

- none
