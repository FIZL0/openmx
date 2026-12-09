# B127 — no release was due after V157; nothing to fix

The runner filed B127 because no new release appeared after V157 merged. V157 made no release on purpose: its commit is "V157: no release; nothing for players since v0.29.0". There was no failed release workflow to read, so nothing to fix. This is the same case as B126 (after V156).

## What I checked

- `gh release list`: v0.29.0 is the latest release (2026-12-08).
- `gh run list`: no failed run. V157's pages run shows "cancelled" only because the next push to main replaced it (concurrency); the following runs passed. The 0.29.0 release run passed.
- `git diff --stat v0.29.0..main` outside plan/ and journal/: only B125's site-deploy retry (pages.yml), its test (player_build.rs) and RELEASE_NOTES.md emptied after 0.29.0. RELEASE_NOTES.md has no player lines, so no release is due.
- Cargo.toml version is 0.29.0, matching the latest tag.

## Not reproduced

The missing release was a choice, not a failure. No code changed.

## Note for the runner

An idle auto release that decides "no release" still gets a "Fix the release" follow-up (B126, B127). The runner should not file one when the V task's commit says no release.

## Not verified

- none
