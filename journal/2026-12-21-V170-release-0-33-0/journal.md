# V170 — release 0.33.0

Released openMX 0.33.0 with `tools/release.sh`, as V169 did 0.32.0.

## What I did

- No CHANGELOG.md here: player notes live in RELEASE_NOTES.md, empty after v0.32.0.
- Product commits since v0.32.0: B162 (software display blend over the views), B165 (that blend across split-screen seams), B164a (software fades MX vs. ATV plant models see-through). Two note lines cover them.
- Left out research, test and plan commits (R103–R105, T87–T90).
- Minor bump (0.33.0), the rule since 0.22.0 for releases with player changes.
- Ran `OPENMX_RELEASE_BRANCH=task/V170 tools/release.sh 0.33.0 publish` with `~/.cargo/bin`, mise's shims and `~/.local/bin` first on PATH (V169's lesson: the git credential helper is in `~/.local/bin`). It ran through in one go.

## What failed

- nothing

## Result

- `gh release view v0.33.0`: published, not a draft, 11 assets.
- FIZL0/apps' source rebuild is run 50970871395.

## Not verified

- The pages run's result: the runner checks the release after the merge.
- The Mac app was not run on a Mac (none here); it only builds and packs.
- The iPhone and Android apps were not installed on a device (the release only builds them).
