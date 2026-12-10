# T37: Sniper Fallback Build on a GitHub Runner

Result: workflow input added. The fallback run itself is not verified yet. It waits for `done` to push the branch, then a dispatch (T37a).

## Why

- B139 skipped this check. B115 ran the sniper SDK fallback only locally.
- `tools/sniper-image.sh` has a fallback that builds the Steam Runtime sniper SDK image from repo.steampowered.com. It is used only when Valve's registry is down.
- The Linux job in `.github/workflows/pages.yml` never took that path on a runner.

## What changed

- `.github/workflows/pages.yml`
  - New `workflow_dispatch` boolean input `sniper_fallback`.
  - The Linux job's `tools/sniper-image.sh` step sets `SNIPER_IMAGE_SKIP_PULL=1` when the input is true.
  - Otherwise the variable is empty, so pushes behave as before.
  - Concurrency group is now `github.ref_name` instead of a fixed `main`. Releases keep `release`.
  - Why: GitHub keeps only the newest queued run per group. A dispatch on another branch could otherwise cancel main's queued check.
- YAML parsed with Python `yaml` to check the keys.

## Safety

- Since P392, a `workflow_dispatch` of `pages.yml` deploys nothing. Deploy runs only on a published release.
- So a dispatch is safe.

## Not verified

- The fallback build on a GitHub runner. The input must be on GitHub before the dispatch can use it.
- A `git push` of `task/T37` before `done` was refused by the session's git fence. Only `agent-runner done` pushes.
- Plan after `done`:
  - `gh workflow run pages.yml --ref task/T37 -f sniper_fallback=true`
  - Read the Linux job.
  - Result goes in T37a's note. T37a also runs the dispatch on main after merge, if needed.
