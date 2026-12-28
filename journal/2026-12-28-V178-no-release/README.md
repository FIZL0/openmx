# V178 — auto release: nothing to release

No release made. Nothing has changed for players since v0.36.0 (published 2026-12-28 07:24 UTC by V177, tag at c9bb71385).

## What I checked (2026-12-28)

- `git diff --stat c9bb71385..HEAD`: only T110 has landed since. It changes tests (crates/game-sim/tests/atv_quad/replay.rs and sim_frame.rs), research/, a finding note, journal/, plan/ and RELEASE_NOTES.md. RELEASE_NOTES.md was emptied by tools/release.sh after the release.
- The same diff, limited to crates/ outside tests, web/, tools/, Cargo.toml and Cargo.lock, is empty. No shipped code changed.
- origin/main is ba2209fd9, the commit before the plan commit cfaf91e72 this branch starts from.
- RELEASE_NOTES.md has no "- " lines. There is no CHANGELOG.md in openmx.
- `gh release view v0.36.0`: not a draft, 11 assets. `gh release list` marks it Latest.
- openmx.dev/version.txt reads `v0.36.0 c9bb713`.

## Decision

- No 0.36.1. It would be the same game under a new number, with empty notes. Same call as V171, V173, V174 and V175.
- So the task's check (a new tag) is not met, on purpose.

## The loop

- agent-runner may file a false "Fix the release" task about 2 hours after this lands. See journal/2026-12-25-B177-release-loop-filed/README.md.
- It is a false alarm. It should point at B177 and not make a release.
- B178 already asks whether to stop idle releases. It is still open. Nothing new was filed or asked.

## Not verified

- The pages run 52256048878 on main (T110's merge) was still in progress when I looked. It is not a release run.
- Whether the false "Fix the release" task appears this time. I did not watch for it.
