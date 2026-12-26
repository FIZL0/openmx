# V176 — release 0.35.0

Released openMX 0.35.0 with `tools/release.sh`, published 2026-12-26 00:07 UTC.

Unlike V173-V175, which had nothing to release, F126, F127, B179 and B180 changed what players see since 0.34.0.

## What I did

- No CHANGELOG.md here: player notes live in RELEASE_NOTES.md. Wrote 2 lines from the journals of F126 and F127 (big screens) and B180 (far plants' light under the default smooth setting; B179 is the same for `--plants original`).
- Left out test, triage, research and plan commits.
- Minor bump (0.34.0 to 0.35.0), the rule since 0.22.0 for releases with player changes.
- Ran `OPENMX_RELEASE_BRANCH=task/V176 tools/release.sh 0.35.0 publish` with `~/.cargo/bin`, mise's shims and `~/.local/bin` first on PATH. It ran through in one go.

## What failed

- nothing

## Result

- Main's pages run 51867387664, CI included, passed on the last code commit, 4eacf11a2, before publishing.
- `gh release view v0.35.0`: not a draft, 11 assets, Latest. Release commit 8853e61dd.
- `sha256sum -c SHA256SUMS` in dist/release: all 8 files OK.
- Linux and Windows binaries: no lines with the builder's home folder.
- The Linux binary carries the text v0.35.0.
- web.tar.gz's version.txt reads `v0.35.0 8853e61`.
- The pages run 51868608433 passed; openmx.dev/version.txt reads `v0.35.0 8853e61`, as in web.tar.gz.
- The FIZL0/apps source runs 51868608067 and 51868640512 passed; the live source.json lists openMX 0.35.0. The first run only commits it, the second deploys it, so it reads 0.34.0 for a minute.
- The released Linux binary rode free06 headless for 30 frames, and its picture looks right.

## Not verified

- The Windows, Mac, iPhone and Android builds were only built and packed, not run on those systems.
- The big screens and far plants were not shot again on the release build; F126, F127 and B180 checked them on their own builds.
- The Mac, iPhone and Android files were not searched for the home folder in this release.
