# B118 — V153 release: "no release appeared after the merge"

The release was not missing. openMX 0.27.0 (tag v0.27.0) is published on GitHub with all 11 assets (apk, ipa, linux, macos dmg, windows exe/zip, web.tar.gz, altstore-source.json, SHA256SUMS + .sig). Nothing to fix in this repo.

Next: agent-runner's post-merge release check should accept a release whose tag matches the version on main even when it was published before the merge (it lives in agent-runner, not openmx).

## What I found

- V153 published v0.27.0 itself with tools/release.sh at 2026-12-08 01:07 UTC (commit 6dda61f27 "Release v0.27.0", Cargo.toml version 0.27.0; release notes emptied in 76e392a5a).
- V153's branch merged later, at 02:54 UTC (928a9c8bc). So the runner's check for a release that appeared after the merge saw none, though the release was already there.
- `gh run list`: the only failed run near then is the Pages run 47983009122 for "Merge branch 'task/B113'" (04:04 UTC). `gh run view --log-failed`: the docker pull of registry.gitlab.steamos.cloud/steamrt/sniper/sdk:latest got 502 Bad Gateway three times. That is an outage at the registry, not a release fault; later Pages runs on main passed (e.g. 47997156960).
- There is no release workflow that tags on push here: releases go up from tools/release.sh; pages.yml also runs on the release event (run 47959786383 "openMX 0.27.0" passed).

## Reproduced

No. The release exists. The "no release" report came from the check's timing.

## Not verified

None. The release and its assets were checked with `gh release view v0.27.0`.
