# T44: Run the pages.yml fallback build check on a GitHub runner

Result: already done. T37's dispatch on `task/T37` ran the fallback build on a GitHub runner, and it passed. T37a confirmed it. No new run.

## What I did

- Looked at run 48601343097 (https://github.com/FIZL0/openmx/actions/runs/48601343097), dispatched 2026-12-10 17:11 UTC:
  - web, linux (11m26s), windows, ci / test, ci / altstore-source all passed.
  - site skipped, as a branch dispatch never deploys.
- Read the linux job log (job 149348443718):
  - `SNIPER_IMAGE_SKIP_PULL: 1`: the switch was on.
  - `sniper image: built registry.gitlab.steamos.cloud/steamrt/sniper/sdk:latest from https://repo.steampowered.com/steamrt-images-sniper/snapshots/latest-public-stable`
  - The Linux build then passed.
- Checked that `.github/workflows/pages.yml` and `tools/sniper-image.sh` have not changed since then (`git log` on both: empty). So main runs the same code.

## Not verified

- No dispatch on main itself. On main, a dispatch would also deploy the site. The code is the same as the branch run, so I did not start one.
