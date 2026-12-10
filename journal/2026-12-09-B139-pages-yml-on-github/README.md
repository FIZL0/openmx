# B139 — check pages.yml on GitHub after B115

## Task

- B115 changed pages.yml's linux job so a down Steam registry (registry.gitlab.steamos.cloud) no longer fails it.
- `tools/sniper-image.sh` retries the docker pull for about 2 min.
- If the pull still fails, it builds the same sniper SDK image from repo.steampowered.com.
- B115 could not check pages.yml on GitHub, because it only runs after the merge to main.
- B139 is that check.

## What I did

- Ran `gh run list --workflow pages.yml --limit 60`.
- B115 merged 2026-12-08 01:17 -0500 (commit 3a5687b5c).
- The 60 most recent runs are all after the merge:
  - 46 succeeded.
  - 12 were cancelled by newer pushes.
  - 2 were still running when checked.
  - None failed.
- Run 48465956866 (latest completed, 2026-12-10T03:38Z) jobs:
  - linux: success
  - windows: success
  - web: success
  - ci / test: success
  - ci / altstore-source: success
  - site: skipped
- Its linux log:
  - The "Run tools/sniper-image.sh" step pulled `registry.gitlab.steamos.cloud/steamrt/sniper/sdk:latest` on the first try (03:39:04 to 03:39:47).
  - The build step then printed "sniper image: ... is here".
  - So the new step works on GitHub's runner.

## Reproduce

- The original failure (registry 502) cannot be shown today. The registry answers now.
- The B139 gap (the GitHub check never done) is closed by the run list above.
- No code changed.

## Fallback path

- B115 ran the fallback locally on this machine. See [fallback.txt](../2026-12-07-B115-pages-sniper-image/fallback.txt).
- Pulls failed 5 times. Then the tarball and Dockerfile passed SHA256SUMS, and the image built.

## Not verified

- The fallback path on a GitHub runner.
  - It only runs when Valve's registry is down.
  - Forcing it needs a push or a manual dispatch of pages.yml, which deploys the public site.
  - B115 ran it locally on Linux docker with the same commands.
