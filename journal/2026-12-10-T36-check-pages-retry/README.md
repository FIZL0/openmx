# T36: check B125's pages retry on a real release

Result: not run yet. No release has run the new `pages.yml`, so the check waits for version 0.30.0.

## Why it cannot run yet

- `.github/workflows/pages.yml` runs on `release: types: [published]`.
- B125's changes (the retry and the per-attempt upload name) landed on main 2026-12-09 at about 00:55 UTC, in commits 72207f536 and 2ae32a06a.
- The latest release, v0.29.0, was tagged 2026-12-08 21:40 UTC. Its release run (48169752030, 2026-12-09 00:50 UTC) used the tag's older `pages.yml`, without B125's change.
- V166 (auto release, 2026-12-09) made no release. Nothing new has gone to players since v0.29.0.
- Push runs of pages.yml since then all passed. The retry and the new artifact name only matter on the release run, so they are still unchecked.

## What is left

- Park the task until version 0.30.0 is released: `done --blocked` with `--until version:0.30.0`.
- After that release, check the run:
  - `gh run list --workflow pages.yml --event release`
  - Open that run's job log. Look at the deploy step and the artifact name `github-pages-<attempt>`.

## Not verified

- The check itself. It needs the next published release.
