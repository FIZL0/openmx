# V177 — release 0.36.0

Released openMX 0.36.0 with `tools/release.sh`, published 2026-12-28 07:24 UTC.

Minor bump, because players see changes since 0.35.0.

## What I did

- No CHANGELOG.md here: player notes live in RELEASE_NOTES.md, which the script empties after a release. Wrote 6 lines from these journals:
  - B181: mod store uploads work again.
  - F129 and B182: Upload again skips parts already sent; refusal words are plain.
  - MD260 and F128: MXA tracks get ground texture, props, stadium, and PNG/JPEG pictures.
  - T107: MX vs. ATV camera flashes burst as a stunt starts, for AI riders too.
  - B183: the rider's arms are right after a wreck put-back.
  - MD198a: quads' wreck turns the controls off and moves the centre of mass.
- Left out:
  - MD253 (Untamed wheel sweep on knockable bales): a code search found no use of it in the game's own code, only in the sim and its tests.
  - P383a: a mod store pack, not part of the release.
  - Test, triage, research and plan commits.
- Minor bump (0.35.0 to 0.36.0), the rule since 0.22.0 for releases with player changes.
- Ran a `--dry-run` first, then `OPENMX_RELEASE_BRANCH=task/V177 tools/release.sh 0.36.0 publish` with `~/.cargo/bin`, mise's shims and `~/.local/bin` first on PATH. It ran through in one go.

## What failed

- nothing

## Result

- Main's pages run 52239791214 passed on 2c86c8f3b, the last code commit, before publishing.
- `gh release view v0.36.0`: not a draft, 11 assets, Latest. Release commit c9bb71385.
- `sha256sum -c SHA256SUMS` in dist/release: all 8 files OK.
- Linux and Windows binaries: no lines with the builder's home folder.
- Both binaries carry the text v0.36.0. The Linux one's `--version` says `openmx v0.36.0 · c9bb713`.
- The release pages run 52247534836 passed. Its ci, linux, web and windows jobs are skipped on a release; only its site job runs.
- openmx.dev/version.txt reads `v0.36.0 c9bb713`, as in web.tar.gz.
- The FIZL0/apps source runs 52247534148 and 52247573932 passed; the live source.json lists openMX 0.36.0.
- The released Linux binary rode free06 headless for 30 frames, and its picture looks right.

## Not verified

- The Windows, Mac, iPhone and Android builds were only built and packed, not run on those systems.
- The six changes were not tried again on the release build. Their own tasks checked them. The quad wreck and arm changes were only checked in tests, not by eye.
- The Mac, iPhone and Android files were not searched for the home folder in this release.
