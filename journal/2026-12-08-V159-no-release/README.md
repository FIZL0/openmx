# V159 — no release; nothing for players since v0.29.0

Auto release (idle). No version bump, no tag.

## What I checked

- `gh release list`: v0.29.0 is the latest release (2026-12-08); Cargo.toml is 0.29.0.
- `git diff --stat v0.29.0 origin/main` outside plan/ and journal/: only B125's site-deploy retry (pages.yml), its test (player_build.rs) and RELEASE_NOTES.md emptied after 0.29.0.
- RELEASE_NOTES.md holds no lines. There is no CHANGELOG.md; tools/release.sh reads RELEASE_NOTES.md.
- MD259 (listed ahead) is still blocked on a real .mxatrack, so it has not landed.

Nothing for players changed, so no release is due. Same as V157 and V158.

After V157 and V158 the runner filed a "Fix the release" B task (B127, B128) because no new tag appeared. That loop is agent-runner's, not openmx's.

## Not verified

- none
