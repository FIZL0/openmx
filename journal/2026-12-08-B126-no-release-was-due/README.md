# B126 — no release was due after V156; nothing to fix

The runner filed B126 because no new release appeared after V156 merged. V156 made no release on purpose: its commit is "V156: no release; nothing changed since v0.29.0". So there was no failed workflow to read and nothing to fix.

## What I checked

- `gh release list`: v0.29.0 is the latest release (published 2026-12-08), with 11 assets.
- `gh run list`: the `openMX 0.29.0` release run passed; V156's pages run passed. No failed release run.
- `git diff --stat v0.29.0..main` outside plan/ and journal/: only B125's site-deploy retry (pages.yml), its test (player_build.rs) and RELEASE_NOTES.md emptied after 0.29.0. Nothing for players, so no release is due (V157 found the same).
- Cargo.toml version is 0.29.0, matching the latest tag.

## Not reproduced

There is no bug to reproduce: the missing release was a choice, not a failure. No code changed.

## Not verified

- none
