# V167 — release 0.30.0

Released openMX 0.30.0 with `tools/release.sh`, as V155 did 0.29.0.

## What I did

- No CHANGELOG.md here: player notes live in RELEASE_NOTES.md, which was empty after v0.29.0.
- V156–V166 found nothing for players. Since then about 23 product commits landed. Added nine lines for them: the 16-Bit Colour setting (F114), MX vs. ATV camera flashes (F119), sun flare (F118), and the plant, render and sound fixes (B137, B140, B141, B146, B147, B148, B149, B150, B152, B153, B155).
- Left out research, test and plan commits.
- Minor bump (0.30.0), the rule since 0.22.0 for releases with player changes.
- Ran `OPENMX_RELEASE_BRANCH=task/V167 tools/release.sh 0.30.0 publish` with `~/.cargo/bin` and mise's shims first on PATH.

## Result

- Every build passed on the first run.
- `gh release view v0.30.0`: published, not a draft, 11 assets.
- The release's pages run (48826108927) passed, so openmx.dev carries 0.30.0.
- Commits on task/V167: the notes, "Release v0.30.0" (the tag) and "Release notes: emptied after v0.30.0".
- It started FIZL0/apps' source rebuild (run 48826107350).

## Not verified

- The Mac app was not run on a Mac (none here); it only builds and packs.
- The iPhone and Android apps were not installed on a device (the release only builds them).
