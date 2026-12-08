# V155 — release 0.29.0

Released openMX 0.29.0 with `tools/release.sh`, as V154 did 0.28.0.

## What I did

- No CHANGELOG.md here: player notes live in RELEASE_NOTES.md, which was empty after v0.28.0.
- Added two lines for the player changes since v0.28.0: free09's near detail in the open world (F115) and MX vs. ATV maps' detail repeat (B124). Left out research (R89) and plan commits.
- Minor bump (0.29.0), the rule since 0.22.0 for releases with player changes.
- MD259 (ahead) is blocked on a person giving a real .mxatrack; the release does not wait for it.
- Ran `OPENMX_RELEASE_BRANCH=task/V155 tools/release.sh 0.29.0 publish` with `~/.cargo/bin` and mise's shims first on PATH.

## Result

- Every build passed on the first run.
- `gh release view v0.29.0`: published, not a draft, 11 assets.
- Commits on task/V155: "Release v0.29.0" (the tag) and "Release notes: emptied after v0.29.0".
- It started FIZL0/apps' source rebuild (run 48169748805).

## Not verified

- The Mac app was not run on a Mac (none here); it only builds and packs.
- The iPhone and Android apps were not installed on a device (the release only builds them).
