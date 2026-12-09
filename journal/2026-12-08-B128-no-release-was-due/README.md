# B128 — no release was due after V158; nothing to fix

The runner filed B128 because no new release appeared after V158 merged. V158 made no release on purpose: its commit is "V158: no release; nothing for players since v0.29.0". There is no failed release run to read, so nothing to fix. Same as B126 (after V156).

## What I checked

- `gh release list`: v0.29.0 is the latest release (2026-12-08).
- `gh run list`: only `pages` runs since; all passed or were cancelled by a newer push. No failed run. There is no release.yml (workflows: ci.yml, pages.yml).
- `git diff --stat v0.29.0 main` outside plan/ and journal/: only B125's site-deploy retry (pages.yml), its test (player_build.rs) and RELEASE_NOTES.md emptied after 0.29.0. Nothing for players, so no release is due.
- Cargo.toml version is 0.29.0, matching the latest tag.

## Not reproduced

No bug: the missing release was a choice, not a failure. No code changed.

The runner keeps filing "Fix the release" tasks after a V task that chose not to release (B126, B128). That is a runner behaviour in agent-runner, not openmx, so it is left for the person.

## Not verified

- none
