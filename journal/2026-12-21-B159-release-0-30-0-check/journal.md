# B159 — release of 0.30.0: no fault found

- Task: follow-up to V167 (release openMX 0.30.0). It said no release appeared after the merge.
- Asked to read the release workflow's failure log, fix it, and publish.

## Reproduce attempt (main's state, 2026-12-21)

- `gh run list`: no failed runs.
- This repo has no release workflow. Only `ci.yml` and `pages.yml` exist.
- Releases are made locally by `tools/release.sh`. V167's journal says so.
- `gh release list`: openMX 0.30.0 (tag `v0.30.0`) is Latest.
  - Published 2026-12-11T16:32:25Z. Not a draft.
  - 11 assets: Linux, Windows, macOS, iOS, Android, web, SHA256SUMS + sig, altstore-source.json.
  - Downloads already in the hundreds.
- Tag `v0.30.0` points at commit 80e651008 "Release v0.30.0", which is on main.
- Cargo.toml on main says version 0.30.0.
- The tag's pages run 48826108927 passed.
- Likely cause of the follow-up:
  - V167 published the release from its task branch at 16:32Z.
  - Its merge came later, at about 17:37Z (commit 6cb34979d).
  - A check that looks for a release workflow run, or a release after the merge, finds none.
  - That check is in the runner, not in this repo.

## Result

- The bug did not reproduce. Nothing to fix in openmx.
- Blocked: asking the person to close it.

## Not verified

- How the runner decided "no release appeared". Its check lives outside this repo, and I could not see its log line.
