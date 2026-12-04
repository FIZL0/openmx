# V142 — release 0.22.0

Released openmx 0.22.0. This is a minor bump from 0.21.0.

## What changed since 0.21.0

- Faster phone ground.
- Auto graphics steps down.
- Store fixes.
- Split-screen helicopter push.

## How it was released

- Wrote the RELEASE_NOTES.md bullets in commit f5f16b77e.
- Ran `tools/release.sh 0.22.0 publish` with `OPENMX_RELEASE_BRANCH=task/V142` and `~/.cargo/bin` first on PATH.
- The script committed "Release v0.22.0" (Cargo.toml and Cargo.lock).
- It built all platforms.
- It published v0.22.0 on GitHub with 11 assets.
- It triggered a source rebuild in FIZL0/apps.
- It emptied RELEASE_NOTES.md.

## First try failed

- The first run used a trimmed PATH that lacked `gh`. `gh` lives in `~/.local/share/mise/shims`.
- `tools/ios-source.sh` failed with "gh: command not found" after the builds.
- The rerun used the full PATH. It reused the version commit and the cached builds, and it succeeded.

## Notes

- This project has no CHANGELOG.md. RELEASE_NOTES.md plays that role.
- The pages release run (deploys openmx.dev) was queued when the release finished. The runner checks it after merge.

## Not verified

- None. The release workflow is checked by the runner.

## Next

- None.
