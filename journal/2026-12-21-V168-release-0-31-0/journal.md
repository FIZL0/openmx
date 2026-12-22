# V168 — release 0.31.0

Released openMX 0.31.0 with `tools/release.sh`, as V167 did 0.30.0.

## What I did

- No CHANGELOG.md here: player notes live in RELEASE_NOTES.md, empty after v0.30.0.
- Product commits since v0.30.0: F119a (every 4th stadium camera flash), B156 (software disc-map ground paint), B157 (software far bushes), B158 (plant fade under `--plants original`). Three note lines cover them.
- Left out research, test and plan commits (R98–R100, T56–T72, B155a1, B159).
- Minor bump (0.31.0), the rule since 0.22.0 for releases with player changes.
- Ran `OPENMX_RELEASE_BRANCH=task/V168 tools/release.sh 0.31.0 publish` with `~/.cargo/bin` and mise's shims first on PATH.

## Result

- Every build passed on the first run.
- `gh release view v0.31.0`: published, not a draft, 11 assets.
- The release's pages run (50936608072) passed, so openmx.dev carries 0.31.0.
- Commits on task/V168: the notes, "Release v0.31.0" (the tag) and "Release notes: emptied after v0.31.0".
- It started FIZL0/apps' source rebuild (run 50936607679).

## Not verified

- The Mac app was not run on a Mac (none here); it only builds and packs.
- The iPhone and Android apps were not installed on a device (the release only builds them).
