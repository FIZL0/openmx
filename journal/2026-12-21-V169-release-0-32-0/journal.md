# V169 — release 0.32.0

Released openMX 0.32.0 with `tools/release.sh`, as V168 did 0.31.0.

## What I did

- No CHANGELOG.md here: player notes live in RELEASE_NOTES.md, empty after v0.31.0.
- Product commits since v0.31.0: B160 (software MX vs. ATV bushes read bilinearly), F121 (software fade of MX vs. ATV plant models), B161 (web build rides an installed streamed world), B163 (additive glows past full strength on the GPU). Three note lines cover them.
- Left out research, test, cleanup and plan commits (R101, R102, T73–T86, C50, F122, F123).
- Minor bump (0.32.0), the rule since 0.22.0 for releases with player changes.
- Ran `OPENMX_RELEASE_BRANCH=task/V169 tools/release.sh 0.32.0 publish` with `~/.cargo/bin` and mise's shims first on PATH.

## What failed

- I gave the script a trimmed PATH (cargo, mise shims, /usr/bin). Every build passed and the "Release v0.32.0" commit was made, but `git push` then failed: git's credential helper `git-credential-gh-owner` lives in `~/.local/bin`, which that PATH left out (`'credential-gh-owner' is not a git command`).
- Instead of rebuilding, I ran the script's last steps by hand from a login shell: pushed task/V169, `gh release create v0.32.0 … --latest` with the 11 built assets and dist/release/notes.md, `gh workflow run source -R FIZL0/apps`, then emptied RELEASE_NOTES.md in its own commit.
- Next time: keep `~/.local/bin` on PATH too.

## Result

- `gh release view v0.32.0`: published, not a draft, 11 assets.
- The release's pages run (50955119562) was queued when I finished; FIZL0/apps' source rebuild is run 50955125389.

## Not verified

- The pages run's result: still queued when the task ended; the runner checks the release after the merge.
- The Mac app was not run on a Mac (none here); it only builds and packs.
- The iPhone and Android apps were not installed on a device (the release only builds them).
