# V152 — release 0.26.0

Released openMX 0.26.0 with `tools/release.sh`, as V151 did 0.25.0.

## What I did

- No CHANGELOG.md or release workflow here; player notes live in RELEASE_NOTES.md (2 bullets, from B93b and B94).
- Added 11 player lines for the other changes since v0.25.0: B101, P403 + R81, F105, F103a/F106/F107, F103c, F110, S512 + B97, B83a, F108b, B82 + B95, B91. Left out research, test-only and plan tasks.
- Minor bump (0.26.0), the rule since 0.22.0 for releases with player changes.
- Ran `OPENMX_RELEASE_BRANCH=task/V152 tools/release.sh 0.26.0 publish` with `~/.cargo/bin` and mise's shims first on PATH. Every build passed on the first run; the Mac SDL3 fix from V151 held.

## Result

- `gh release view v0.26.0`: published, not a draft, 11 assets.
- Commits on task/V152: "Release v0.26.0" (the tag) and "Release notes: emptied after v0.26.0".
- It started FIZL0/apps' source rebuild and pages.yml's `release` run for v0.26.0.

## Not verified

- The Mac app was not run on a Mac (none here); it only builds and packs.
- The iPhone and Android apps were not installed on a device (the release only builds them).

Next: none.
