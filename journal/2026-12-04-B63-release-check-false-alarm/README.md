# B63 — 0.22.0 was released; the runner's check missed it

- The 0.22.0 release from V142 is live and complete.
- The runner reported "no release appeared after the merge."
- That report was false. V142 published the release from its task branch at 08:55Z.
- The runner merged the branch at 09:37Z, 42 minutes later.
- The runner only counts a release published after the merge (minus 5 minutes).
- No openmx code changed.

## Reproduced

- agent-runner's own check, `gh_release` in agent_runner/outcome.py, called with the merge time (09:37:33Z), returns `('pending', '')`. That is the false "no release."
- Called with V142's start time (08:44:47Z), it returns `('ok', '')`.
- `gh run view --log-failed` had nothing to read. Every workflow run since V142 passed.
  - Release-event pages run 47301773145 (site job) passed.
  - Main push run 47308278244, "V142: release 0.22.0", passed (linux, windows, web, ci/test, ci/altstore-source).

## Checked the release

- `gh release view v0.22.0`:
  - Published 2026-12-04T08:55:24Z.
  - Not a draft. Marked Latest.
  - 11 assets: android apk, ios ipa, linux binary and tar.gz, macOS dmg, windows exe and zip, web.tar.gz, altstore-source.json, SHA256SUMS, SHA256SUMS.sig.
- SHA256SUMS downloads and lists all 8 builds.
- Tag v0.22.0 is on main. main's Cargo.toml says 0.22.0.

## Why it happens

- This project's release script (tools/release.sh publish) runs inside the V task's worktree.
- So the release always exists before the merge.
- The runner's post-merge check will flag every openmx release this way.

## Not verified

- none

## Next

- Change agent-runner's post-merge release check to count a release published since the V task started, not since the merge.
- That is in the agent-runner repo, outside this task. It was not changed here.
