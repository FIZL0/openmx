# B99: "no release appeared" after V151 was a false alarm

The 0.25.0 release is published and complete; nothing in openMX needed fixing. agent-runner's after-merge release check counted only releases published after the release task's `done`, and V151 published the release about an hour before it ran `done`.

Next: agent-runner's release check should look for a release of the version on main (tag `v<version>`), or start its clock when the V task starts, not at `done`. That code is in agent-runner, not this repo, so it was not changed here.

## What I found

- `gh release view v0.25.0`: created 2026-12-06T04:10:17Z, published 04:15:54Z, 11 assets (Linux, Windows, macOS dmg, Android apk, iOS ipa, web.tar.gz, altstore-source.json, SHA256SUMS + .sig).
- Tag `v0.25.0` is on main; `Cargo.toml` on main says 0.25.0.
- There is no release workflow in `.github/workflows` (only `ci.yml` and `pages.yml`). Releases are built and published from the V task's session, so there was no failed workflow log to read.
- V151 ran `done` at 2026-12-06T05:14:33Z (00:14 local). The runner's check (`agent_runner/outcome.py`, `gh_release`) accepts a release only if it was published no more than 300 s before that time. After 2 hours it filed B99.
- Reproduced with the runner's own function:
  - `gh_release(since=05:14:33Z)` returns `('pending', '')`.
  - `gh_release(since=04:10:00Z)` returns `('ok', '')`.

**Not verified**: none.
