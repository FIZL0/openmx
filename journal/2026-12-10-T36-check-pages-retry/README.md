# T36: check B125's pages retry on a real release

Result: checked on v0.30.0's release run (2026-12-11). The per-attempt name works and the site deployed. The retry step was skipped, because the first deploy worked, so the retry path itself has still never run.

## The v0.30.0 release run (checked 2026-12-21)

- Release v0.30.0 was published 2026-12-11 16:32 UTC. Its tag's `pages.yml` has B125's change.
- Release run 48826108927, attempt 1, job `site`: success in 34 s.
- Upload step: `name: github-pages-1`. Log: "Artifact github-pages-1 has been successfully uploaded!".
- First deploy step: `artifact_name: github-pages-1`. Log: "Found 1 artifact(s)", then "Reported success!".
- `sleep 30` and the second deploy step were skipped, as they should be when the first deploy works.
- The environment URL came out as https://openmx.dev/, so the `deployment || deployment_retry` URL expression works.
- https://openmx.dev/version.txt reads `v0.30.0 80e6510`, so the new site is live.

## Earlier: why it could not run (2026-12-10)

- `.github/workflows/pages.yml` runs only on `release: types: [published]`.
- B125's change landed on main 2026-12-09, after v0.29.0 was tagged, so v0.29.0's release run used the old file.
- The task was first reopened by `--until version:0.30.0`, which matched agent-runner's own version, not openMX's. It was parked again on `--until date:2026-12-12`.

## Not verified

- The retry path (`sleep 30` and the second deploy). It runs only when the first deploy fails, as v0.29.0's did with "0 artifacts". That failure did not happen on v0.30.0. Forcing it would mean breaking a live deploy of openmx.dev, so it was not tried.
- A re-run (attempt 2) of a release run, where the per-attempt name matters most. No release run has been re-run since B125.
