# V154 — release 0.28.0

Released openMX 0.28.0 with `tools/release.sh`, as V153 did 0.27.0.

## What I did

- No CHANGELOG.md here: player notes live in RELEASE_NOTES.md, and `tools/release.sh` sets the version, tags, builds and uploads.
- RELEASE_NOTES.md held one line (B119/B123, the paint angle). Added three for the other player changes since v0.27.0: the freeride ground's paint and near detail (B113, B114, B116, B117b), the front tire's spray (F113), and the iPhone lock crash plus the sunk car from the pause (B120, B121). Left out research (R*), tests, CI (B115), the gpu.rs split (C49) and plan commits.
- Minor bump (0.28.0), the rule since 0.22.0 for releases with player changes.
- Ran `OPENMX_RELEASE_BRANCH=task/V154 tools/release.sh 0.28.0 publish` with `~/.cargo/bin` and mise's shims first on PATH.

## Result

- Every build passed on the first run.
- `gh release view v0.28.0`: published, not a draft, 11 assets.
- Commits on task/V154: "Release v0.28.0" (the tag) and "Release notes: emptied after v0.28.0".
- It started FIZL0/apps' source rebuild (run 48130165917).

## Not verified

- The Mac app was not run on a Mac (none here); it only builds and packs.
- The iPhone and Android apps were not installed on a device (the release only builds them).

Next: none.
