# T36: check B125's pages retry on a real release

Result: not run yet. No release has run the new `pages.yml`, so the check waits for openMX's next release (0.30.0).

## Why it cannot run yet

- `.github/workflows/pages.yml` runs on `release: types: [published]`.
- B125's changes (the retry and the per-attempt upload name) landed on main 2026-12-09 at about 00:55 UTC, in commits 72207f536 and 2ae32a06a.
- The latest release, v0.29.0, was tagged 2026-12-08 21:40 UTC. Its release run (48169752030, 2026-12-09 00:50 UTC) used the tag's older `pages.yml`, without B125's change.
- V166 (auto release, 2026-12-09) made no release. Nothing new has gone to players since v0.29.0.
- Push runs of pages.yml since then all passed. The retry and the new artifact name only matter on the release run, so they are still unchecked.

## Reopened 2026-12-10, still no release

- The task was reopened with "version 0.30.0 passed", but openMX has no 0.30.0.
- `gh release list` shows v0.29.0 as latest. There is no v0.30* tag. Cargo.toml's workspace version on main is still 0.29.0.
- `gh run list --workflow pages.yml --event release` shows the newest release run is still v0.29.0 (48169752030).
- Likely cause: the runner's `--until version:0.30.0` check matched agent-runner's own version (v0.117.0), not openMX's. So that check cannot be used to wait for an openMX release.
- The plan shows the next auto release at 20 landed tasks, 12/20 so far.
- Parked again with `--until date:2026-12-12` to look again then.

## What is left

- Park the task on `--until date:2026-12-12`, because the version check misfires. Use `done --blocked` with that `--until`.
- After that release, check the run:
  - `gh run list --workflow pages.yml --event release`
  - Open that run's job log. Look at the deploy step and the artifact name `github-pages-<attempt>`.

## Not verified

- The check itself. It needs the next published release.
