# T37a: Confirm the pages.yml sniper fallback run

Result: T37's own dispatch passed, so no new run. The Linux job built the sniper SDK from repo.steampowered.com and passed.

## Task

- Run `pages.yml` with its `sniper_fallback` switch on.
- Check the Linux job builds the sniper SDK from repo.steampowered.com and passes.
- If T37's dispatch already passed, only confirm its run link.

## What I did

- No new dispatch.
- T37's dispatch on `task/T37` already passed:
  - Run 48601343097: https://github.com/FIZL0/openmx/actions/runs/48601343097
  - Started 2026-12-10 17:11 UTC.
  - Every job green: web, linux (11m26s), windows, ci / test, ci / altstore-source.
  - `site` skipped, as a branch dispatch never deploys.
- The linux job log shows:
  - `SNIPER_IMAGE_SKIP_PULL: 1`, so the switch reached `tools/sniper-image.sh`.
  - `sniper image: built registry.gitlab.steamos.cloud/steamrt/sniper/sdk:latest from https://repo.steampowered.com/steamrt-images-sniper/snapshots/latest-public-stable`
  - Then the Linux build passed.

## How checked

- `gh run view 48601343097`
- `gh run view --log --job 149348443718`, grepped for `steampowered` and `SNIPER_IMAGE_SKIP_PULL`.

## Not verified

- A dispatch on main itself was not run.
- T37's run was on `task/T37`. `pages.yml` and `tools/sniper-image.sh` have not changed on main since T37 merged, so the same code ran.
- No code changed.
