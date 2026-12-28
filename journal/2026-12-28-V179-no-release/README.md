# V179 — auto release (idle): nothing to release

No release made. Nothing has changed for players since v0.36.0 (published 2026-12-28 07:24 UTC, tag commit c9bb713).

## What I checked (2026-12-28)

- `git diff --stat v0.36.0..HEAD` (HEAD c607d089f): only these changed.
  - T110: quad replay tests. Research only.
  - B184: tools/release-check.sh, its runner.toml setting, and its test crates/openmx/tests/release_check.rs.
  - V177 and V178 journals, plan files, and RELEASE_NOTES.md (emptied by the 0.36.0 release).
- In crates/, only three files changed, all under tests/. Cargo.toml and Cargo.lock are unchanged.
- `git fetch`, then HEAD..origin/main is empty.
- RELEASE_NOTES.md has no "- " lines. There is no CHANGELOG.md in openmx.
- `gh release list` marks v0.36.0 Latest. `gh release view v0.36.0`: not a draft, 11 assets.
- openmx.dev/version.txt reads `v0.36.0 c9bb713`.
- `tools/release-check.sh <now>` exits 0. No release is due.

## Decision

- No 0.36.1. It would be the same game under a new number, with empty notes. Same call as V178.
- So the task's check (a new tag) is not met, on purpose.

## The loop

- B184 added the release check, so no false "Fix the release" task should follow this time.
- This is the first real use of that check.
- B178 still holds the open question on idle releases. Nothing new was filed.

## Not verified

- That the live runner uses the new check. It runs after this session ends.
- The pages run 52285252312 on main (B184's merge) was still in progress when I looked. It is not a release run.
