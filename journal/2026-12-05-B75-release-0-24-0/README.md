# B75 — release 0.24.0 (V150 made none)

## The bug

- V150 published no release. No workflow failed: this repo has no release workflow (`gh run list --workflow release.yml`: 404). Releases come from `tools/release.sh`, run on this machine.
- V150 ran at 01:17 on 12-05. Only plan and journal commits had landed since v0.23.0, so it made no release.
- After that, game changes landed: B52, P399, B73, S510, S510c, S515, S511.
- Before (12-05, ~13:00): `gh release list` showed v0.23.0 as Latest. `git log v0.23.0..main` had 123 commits.

## What I did

- Wrote RELEASE_NOTES.md bullets for those changes. The docs agent drafted them. I fixed the iPhone line: B73 makes the menus rest at 30 fps where iOS drew 60.
- Ran `OPENMX_RELEASE_BRANCH=task/B75 tools/release.sh 0.24.0 publish`. It made 0.24.0 a minor bump, as for 0.22.0 and 0.23.0.

## What failed

- First run: my PATH left out mise's shims, so `gh` was missing. The script's early check for an existing release passes silently when gh is missing. The builds went on, then the upload failed. Ran it again with the full PATH and `~/.cargo/bin` first.
- Fixed that: `tools/release.sh` now stops at once when gh is not on PATH. I ran it with a PATH that has no gh, and it stopped before any build.

## After

- The second run published v0.24.0: `gh release view v0.24.0` shows it as not a draft, with 11 assets. It also started FIZL0/apps' source rebuild and emptied RELEASE_NOTES.md.

## Not verified

- The website deploy to openmx.dev. pages.yml runs on the published release after this merge, and the runner checks it.

Next: none.
