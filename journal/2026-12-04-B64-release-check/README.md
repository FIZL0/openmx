# B64 — release check for 0.23.0

No fix needed. The 0.23.0 release is already out. The "no release" alarm was a false one.

reproduced: no

Next: make the runner's release check accept a release whose tag is already on main (agent-runner repo).

## What I checked

- `gh release view v0.23.0` shows openMX 0.23.0 as Latest. It is not a draft or prerelease. Published 2026-12-04 14:23 UTC, with 11 assets (apk, ipa, linux, macOS dmg, windows exe and zip, web.tar.gz, SHA256SUMS with .sig, altstore-source.json).
- Tag v0.23.0 is on commit 3cc23c309, "Release v0.23.0". That commit is on main, and Cargo.toml says 0.23.0.
- `gh run list --status failure` shows no failed run since 2026-11-22.
- The pages run for the release event succeeded. The push run for the V143 merge succeeded.
- https://openmx.dev/version.txt reads `v0.23.0 3cc23c3`.
- There is no failure log, so there was nothing to fix.

## Why it looked missing

- The release is not made by a workflow that runs after the merge.
- `tools/release.sh` published it from the V143 session at 14:23 UTC. The runner merged task/V143 later, at 15:12 UTC.
- A check that looks for a release made after the merge finds none, so it flags a false alarm.
- This project keeps RELEASE_NOTES.md, not CHANGELOG.md.

## Next

- If the runner's release check keeps flagging openmx, it should accept a release whose tag is already on main.
- That change belongs in agent-runner, which is another repo. Nothing was changed there.

## Not verified

- None.
