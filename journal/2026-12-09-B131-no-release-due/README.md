# B131: no release was due after V161, and nothing failed

What I checked:

- No failed run to read. `gh run list -L 30 --status failure`: the last failure was 2026-12-08 (task/B113), before v0.29.0. There is no release.yml. The workflows are ci.yml and pages.yml.
- V161 chose not to release on purpose ("nothing for players since v0.29.0").
- `gh release list`: v0.29.0 is still the latest.
- `git diff --stat v0.29.0..main`, leaving out plan/ and journal/: only pages.yml, crates/openmx/tests/player_build.rs and RELEASE_NOTES.md (emptied). This matches what B129 and B130 found.
- Not reproduced. No release was due, so getting no new tag is correct. I changed no code.
- This is the same loop as B126–B130: a V task skips the release, then a "Fix the release" B task gets filed. The loop comes from agent-runner, which is a separate repository, so I left it alone.

## Not verified

- none
