# V172 — release 0.34.0

Released openMX 0.34.0 with `tools/release.sh`, published 2026-12-25 07:22 UTC.

Follows `2026-12-22-V172-no-release`, which had nothing to release. Player fixes landed on main after that, and B166 landed, so a release was due.

## What I did

- No CHANGELOG.md here: player notes live in RELEASE_NOTES.md, which was empty. Wrote 7 lines from the journals of F125, B167, B168, B169, B170, B171, B171a, B172 and B173.
- B174 (the builder's home folder left out of the builds) has no line: nothing a player sees.
- Left out test, triage and plan commits.
- Minor bump (0.33.0 to 0.34.0), the rule since 0.22.0 for releases with player changes.
- Ran `OPENMX_RELEASE_BRANCH=task/V172 tools/release.sh 0.34.0 publish` with `~/.cargo/bin`, mise's shims and `~/.local/bin` first on PATH. It ran through in one go.

## What failed

- nothing

## Result

- `gh release view v0.34.0`: not a draft, 11 assets, Latest.
- `sha256sum -c SHA256SUMS` in dist/release: all 8 files OK.
- Linux and Windows binaries: no lines with the builder's home folder (B174's first clean release).
- The Linux binary carries the text v0.34.0.
- The pages run 51746768077 passed; openmx.dev/version.txt reads `v0.34.0 48879be`, as in the release's web.tar.gz.
- The FIZL0/apps source runs 51746767461 and 51746800524 passed; the live source.json lists openMX 0.34.0.

## Not verified

- The Windows, Mac, iPhone and Android builds were only built and packed, not run on those systems.
- The Mac, iPhone and Android files were not searched for the home folder in this release (B174 searched its own builds).
