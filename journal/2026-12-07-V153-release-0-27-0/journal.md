# V153 — release 0.27.0

Released openMX 0.27.0 with `tools/release.sh`, as V152 did 0.26.0.

## What I did

- No CHANGELOG.md or release workflow here: player notes live in RELEASE_NOTES.md, and `tools/release.sh` sets the version, tags, builds and uploads.
- RELEASE_NOTES.md was empty. Wrote 10 player lines for the changes since v0.26.0: B101a, B107 + B96, B104, B98, B108–B111, B102, B106, F109, B103, F104c + F111 + F112. Left out research (R*), tests (T*), plan, P400 and B105 (no product change).
- Minor bump (0.27.0), the rule since 0.22.0 for releases with player changes.
- Ran `OPENMX_RELEASE_BRANCH=task/V153 tools/release.sh 0.27.0 publish` with `~/.cargo/bin` and mise's shims first on PATH.

## Result

- Every build passed on the first run.
- `gh release view v0.27.0`: published, not a draft, 11 assets.
- Commits on task/V153: "Release v0.27.0" (the tag) and "Release notes: emptied after v0.27.0".
- It started FIZL0/apps' source rebuild and pages.yml's `release` run for v0.27.0 (still running when I finished).

## Not verified

- The Mac app was not run on a Mac (none here); it only builds and packs.
- The iPhone and Android apps were not installed on a device (the release only builds them).

Next: none.
