# V143 — release 0.23.0

Released openmx 0.23.0. This is a minor bump from 0.22.0.

## What changed since 0.22.0

- No stutter on a phone's first frame back (B62, F99).
- Phone menus rest at 30 fps (F84), and Android asks its screen for that rate (F98).
- In split screen, two planes push the parked cars (F75a1).

## How it was released

- Wrote the RELEASE_NOTES.md bullets in commit 0003ba14f.
- Ran `tools/release.sh 0.23.0 publish` with `OPENMX_RELEASE_BRANCH=task/V143` and `~/.cargo/bin` first on PATH (full PATH kept, so `gh` was found).
- The script committed "Release v0.23.0" (Cargo.toml and Cargo.lock), built every platform, and published v0.23.0 with 11 assets.
- It triggered a source rebuild in FIZL0/apps, and emptied RELEASE_NOTES.md.

## Notes

- This project has no CHANGELOG.md. RELEASE_NOTES.md plays that role.

## Not verified

- None. The runner checks the release workflow after the merge.

Next: none.
