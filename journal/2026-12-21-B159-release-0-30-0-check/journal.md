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

## Rechecked 2026-12-24

- `gh release view v0.30.0`: still published, not a draft, 11 assets, published 2026-12-11T16:32:25Z. Its tag is an ancestor of this branch.
- Newer releases have been published since: 0.31.0, 0.32.0 and 0.33.0 (Latest), all 2026-12-22 UTC. Cargo.toml says 0.33.0.
- Only `ci.yml` and `pages.yml` exist: still no release workflow.
- The runner's run.log has V167 finished at 2026-12-11T12:37:44 local time ("Released openMX 0.30.0"), merged and pushed seconds later. It gives no reason for filing this follow-up.

## Result

- The bug did not reproduce. Nothing to fix in openmx.
- The question went unanswered for 3 days, so the runner took the recommended answer, "Close it" (not a person's answer; undo with `./run plan plan undo-taken B159`). Closed with no product change.

## Not verified

- The releases page on a person's own device. From this machine, `gh` lists 0.30.0 with its 11 files, and 0.33.0 as Latest. `done` asks for a check by hand when a bug did not reproduce; this is the only one left, and it is optional.
- Why the runner filed "no release appeared". Its run.log was searched for V167 and B159 and does not say. The likely cause above (publish came before the merge) is a guess.
