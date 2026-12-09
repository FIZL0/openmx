# B129 — no release was due after V159; nothing failed

What I checked:

- The task said no release appeared after V159 merged and asked to read the failed release run's log. There is no failed run: `gh run list -L 30` shows no failure; the only workflows are ci.yml and pages.yml, and every pages run since v0.29.0 passed.
- V159 chose not to release on purpose (its journal: journal/2026-12-08-V159-no-release/README.md): nothing for players changed since v0.29.0.
- `gh release list`: v0.29.0 (2026-12-08) is the latest; Cargo.toml is 0.29.0.
- `git diff --stat v0.29.0 HEAD` outside plan/ and journal/: only B125's site deploy retry (.github/workflows/pages.yml), its test (crates/openmx/tests/player_build.rs) and RELEASE_NOTES.md emptied after 0.29.0. RELEASE_NOTES.md holds no lines. There is no CHANGELOG.md.
- Not reproduced: no release was due, so a missing tag is the expected result, not a bug. No code changed.
- Same as B126, B127 and B128. The loop (a V task that skips the release, then a "Fix the release" B task) comes from agent-runner, not openmx; agent-runner is another repository, so I did not change it.

## Not verified

- none
