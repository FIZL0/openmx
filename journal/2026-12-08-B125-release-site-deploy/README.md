# B125 — openMX 0.29.0's website did not deploy

## Summary

- The release was fine. The website was not updated.
- openmx.dev still showed v0.28.0 after v0.29.0 shipped.
- A re-run of the Pages job fixed it. The site now shows v0.29.0.

## What was reported

- After V155 (release openMX 0.29.0) merged, "no release appeared".

## What was actually true

- The GitHub release v0.29.0 was there, with all 11 assets.
- It was published 2026-12-08 21:50 UTC.
- What failed was the `site` job in `pages.yml` on the release event (run 48169752030).
- That job did not update openmx.dev.

## Before

- `curl https://openmx.dev/version.txt` printed `v0.28.0 3139ddb`.

## Why it failed

- `upload-pages-artifact` uploaded `github-pages` without error.
- `deploy-pages` v4.0.5 ran half a second later.
- It said "Found 0 artifact(s)" and "No artifacts named github-pages were found for this workflow run".
- GitHub's artifact list lagged behind the upload.
- githubstatus.com had no open incident.
- The 20 earlier release runs (0.11.0 to 0.28.0) all deployed fine.

## What was tried

- `gh run rerun --failed`. Attempt 2 failed with "Multiple artifacts named github-pages ... count is 2". It saw attempt 1's upload too.
- Deleted both run artifacts with `gh api -X DELETE repos/FIZL0/openmx/actions/artifacts/<id>`. Re-ran.
- Attempt 3 again said "Found 0" right after its upload.
- Deleted that artifact and re-ran. Attempt 4 succeeded.

## Newer actions

- `deploy-pages` v5.0.1 lists artifacts the same way.
- It has no retry. Upgrading would not fix this.

## Fix

- File: `.github/workflows/pages.yml`.
- The first `deploy-pages` step is `continue-on-error`.
- If it failed, sleep 30 s, then run `deploy-pages` a second time in the same attempt (step id `deployment_retry`).
- The environment URL takes whichever step's `page_url` is set.
- The upload is named `github-pages-<run attempt>`, and both deploy steps ask for that name.
  A manual re-run then finds only its own upload, not the failed attempt's ("Multiple artifacts"), so no artifact deleting by hand.
  (Added after the spec review pointed out the retry alone left re-runs broken.)
- Gate: `crates/openmx/tests/player_build.rs` now asserts that `pages.yml` has two `deploy-pages` steps, `continue-on-error`, the retry condition, and the per-attempt name in all three places.
- `cargo test -p openmx --test player_build`: 3 passed.

## After

- `curl https://openmx.dev/version.txt` prints `v0.29.0 350e88a`.
- The release is published on the site.

## Not verified

- The new workflow has not run on GitHub at all: the site job only runs on a published release, so the next release (0.30.0) is its first run. The per-attempt name uses the `name` / `artifact_name` inputs both pinned actions already have (seen in the run log).
- The retry path only runs when a release's first deploy fails.
- Forcing a failure would need a fake release.
- No actionlint on this machine. The YAML was parsed with Python's `yaml`, and the step ids were checked.
