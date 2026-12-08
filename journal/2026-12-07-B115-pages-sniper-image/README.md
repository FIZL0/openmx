# B115 — pages.yml's Linux job red: Valve's image registry down

## What happened

- Run 47983009122 (main, 454a6ae8) failed in the linux job before any step ran.
- GitHub pulls the job's container image, `registry.gitlab.steamos.cloud/steamrt/sniper/sdk:latest`.
- It tried three times in about 7 s. Each time `gitlab.steamos.cloud`'s token server answered 502 Bad Gateway.
- The cause is not our code.
- Reproduced here at about 04:30 UTC on 12-08:
  - `docker pull` of that image gives the same 502.
  - `gitlab.steamos.cloud/` itself returns 502.
  - `repo.steampowered.com`, Valve's other download site, returns 200.
- Details: [before.txt](./before.txt).

## Fix

- New `tools/sniper-image.sh`:
  - If the image is already in docker, it does nothing.
  - Otherwise it runs `docker pull` with 5 tries over about 2 min.
  - If the pull still fails, it downloads the same SDK's sysroot tarball and the Dockerfile Valve uses to build the registry image. Both come from `repo.steampowered.com/steamrt-images-sniper/snapshots/latest-public-stable`.
  - It checks both files against `SHA256SUMS`, then runs `docker build` and tags the result with the registry's name.
  - `SNIPER_IMAGE` sets the tag. `SNIPER_IMAGE_SKIP_PULL` skips the pull, so you can try the fallback on a machine that already has the image.
- `pages.yml` linux job:
  - No job container any more.
  - Runs `tools/sniper-image.sh`, then `tools/build.sh linux`.
  - `tools/build.sh linux` builds inside the container, as local builds do. It also checks that glibc is 2.31 or older.
  - Caches `~/.cache/openmx-steamrt`.
- `tools/build.sh linux` runs `tools/sniper-image.sh` before `docker run`. Local builds survive the outage too. Its image name reads `SNIPER_IMAGE`.
- `crates/openmx/tests/player_build.rs` pins this:
  - `pages.yml` has no `container:` line.
  - `pages.yml` runs `tools/sniper-image.sh` and `tools/build.sh linux`.
  - `build.sh linux` gets the image before `docker run`.
  - The script has a sha256-checked fallback from repo.steampowered.com.
  - These asserts fail on main's `pages.yml`, which has a job container and no `build.sh linux` line.

## Checks

- Fallback, with the registry still returning 502:
  - Ran `SNIPER_IMAGE=openmx-b115-sniper:test tools/sniper-image.sh`.
  - The 5 pull tries failed, with waits between them.
  - Both checksums passed, and the image was built.
  - Log: [fallback.txt](./fallback.txt).
  - The pull tries hit Docker Hub for the test tag, not the real registry.
- Full `tools/build.sh linux` in the fallback-built image:
  - Release build passed.
  - The binary needs GLIBC_2.30, which is within sniper's 2.31.
  - Log: [after-build.txt](./after-build.txt).
  - The test image was removed afterwards.
- `cargo test -p openmx --test player_build`: 3 passed.
  - One earlier run failed. My own `pages.yml` comment contained the word `container:`. I reworded it.
- `pages.yml` parses as YAML.

## Not verified

- The workflow on GitHub itself. It only runs after the merge to main.
  - Whether rust-cache keeps `~/.cache/openmx-steamrt` and `target/steamrt` as hoped is only visible there.
  - A cold cache only makes the job slower.
- The pull-retry path against the real registry name.
  - This machine already has that image, so the script would return at once.
  - The path was run here with a test tag instead.

## Next

- While Valve's registry is down, every run on main takes the fallback: about 1.2 GiB and an image build each time. The image is not cached between runs (it is 5 GB); fine for an outage, worth a cache only if outages get common.
- rust-cache keys on the runner's own Rust, not the container's; the container's toolchain rides in `~/.cache/openmx-steamrt`. Watch the first runs.
- Review found the checksum check took only `<sum> *<name>` lines; it now takes the two-space form too. The pages.yml assert now looks for a `container:` key, not the word.

Next: watch the first `pages` run on main after this lands; nothing else to do.
