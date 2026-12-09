# V166 — no release; nothing for players since v0.29.0

Auto release (idle). No version bump, no tag.

## What I checked

- `gh release list`: v0.29.0 (2026-12-08) is still the latest release; Cargo.toml is 0.29.0.
- `git diff --stat v0.29.0 origin/main` outside plan/ and journal/: still only B125's pages.yml retry, its test player_build.rs and RELEASE_NOTES.md emptied after 0.29.0.
- RELEASE_NOTES.md holds only its comment line. There is no CHANGELOG.md.
- MD259 (listed ahead) is still blocked on a real .mxatrack; it has not landed.

Nothing for players changed, so no release is due. Same as V156–V165.

Each of these idle V tasks is followed by a "Fix the release" B task (B130–B135) that also finds nothing to fix. The runner keeps queuing idle releases while nothing for players lands.

## Not verified

- none
