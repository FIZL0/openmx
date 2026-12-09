# V161 — no release; nothing for players since v0.29.0

Auto release (idle). No version bump, no tag.

## What I checked

- `gh release list`: v0.29.0 is the latest release (2026-12-08); Cargo.toml is 0.29.0.
- `git diff --stat v0.29.0 origin/main` outside plan/ and journal/: still only B125's site-deploy retry (pages.yml), its test (player_build.rs) and RELEASE_NOTES.md emptied after 0.29.0.
- RELEASE_NOTES.md holds no lines. There is no CHANGELOG.md; tools/release.sh reads RELEASE_NOTES.md.
- MD259 (listed ahead) has not landed: it waits on a real .mxatrack from a person.

Nothing for players changed, so no release is due. Same as V156–V160.

## Not verified

- none
