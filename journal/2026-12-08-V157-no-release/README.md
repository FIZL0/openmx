# V157 — no release; nothing for players since v0.29.0

No release made. Since tag v0.29.0 main has plan and journal commits, the emptying of RELEASE_NOTES.md, and B125's fix to the release website deploy (`.github/workflows/pages.yml` retries; a check in `crates/openmx/tests/player_build.rs`). None of it changes the game. RELEASE_NOTES.md is empty, so 0.29.1 would be an empty release. Same call as V156.

## What I checked

- `git diff --stat v0.29.0..HEAD`: outside plan/ and journal/, only pages.yml, player_build.rs and RELEASE_NOTES.md (2 lines removed).
- RELEASE_NOTES.md holds only its header comment.
- Cargo.toml version is 0.29.0; `gh release view v0.29.0` shows the tag with 11 assets.
- No CHANGELOG.md here; player notes live in RELEASE_NOTES.md.

## Not verified

- none
