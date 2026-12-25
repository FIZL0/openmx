# B176 — the release loop: V174 skipped on purpose, no fix made

B176 asked to fix the missing release after V174. V174 skipped it on purpose: nothing changed for players since v0.34.0. B176 publishes no release and changes no code. The false alarm will repeat by itself, so the person has to decide how to stop it.

## What I checked (2026-12-25)

- `gh release list`: latest is v0.34.0 (2026-12-25 07:22 UTC). It is not a draft and has 11 assets.
- `gh run list --status failure`: newest failed run is a pages run from 2026-12-08. There is no failure log to read.
- The pages run for the V174 merge (51766553826) succeeded.
- `git diff --stat v0.34.0..HEAD`: only journal/, plan/ and RELEASE_NOTES.md, which tools/release.sh empties after a release.
- RELEASE_NOTES.md has 0 bullets. Cargo.toml says 0.34.0.

## Reproduced

- "No release appeared after V174" is true on main, before any change: v0.34.0 is latest. It is older than V174's merge (09:56 UTC).
- It is still true after this task, on purpose.

## Why it repeats

Read from the installed agent-runner 0.140.3 code:

- autorelease.py `landed_since_release`: any task that landed since the last release task counts, unless the tree matches the tag outside plan/. Journal files and the emptied RELEASE_NOTES.md make it differ, so a journal-only task counts.
- autorelease.py `nothing_to_release`: holds an idle release back only when CHANGELOG.md has an empty Unreleased section. This repo has no CHANGELOG.md; it uses RELEASE_NOTES.md.
- outcome_release.py `check_releases`: a release task that landed with no GitHub release after 2 hours files a "Fix the release" task. It has no "nothing to release" ending.
- That fix task lands, counts as above, and an idle release is queued again.
- The cycle so far: V173, B175, V174, B176.

## Decision

- No 0.34.1. It would ship the same game under a new number with empty notes.
- Same call as V171, V173 and V174.
- No code changed.

## Ways to stop it (the person picks)

- (a, recommended) In agent-runner: let a release task end as "nothing to release", and do not count journal-only landings.
- (b) Here: set `idle = false` in runner.toml's auto_release. That leaves a release every 20 landed tasks.
- Neither was done. agent-runner is another project, and the idle setting was the person's choice (set 2026-12-03). Nothing was filed in agent-runner.

## Not verified

- That B176's own landing queues the next release. This is read from the code, not watched.
