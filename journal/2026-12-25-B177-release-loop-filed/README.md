# B177 — the release loop: reproduced, not fixed; the fix must be queued in agent-runner

The bug is in agent-runner, another project with its own plan on this machine. This slot may not file a task there, so a person has to queue it. The text to queue is below. No openmx code changed, and the loop is not fixed yet.

## Before the fix (fails on main)

`loop_repro.py`, beside this file, runs the installed agent-runner 0.140.3 in a throwaway repo:

    ~/.local/share/uv/tools/agent-runner/bin/python loop_repro.py

Its output, failing all three checks:

1. counted as landed since the release (want []): `['B1']`
2. idle release queued for it (want ''): `'V1'`
3. fix tasks filed after the wait (want []): one, "Fix the release of Release (V9): no release appeared after the merge..."

`autorelease.py` and `outcome_release.py` on agent-runner's main are identical to the installed ones, so its main has the bug too.

## What was tried

- `plan add` in agent-runner's checkout, exit 3: "nothing written: the current directory is in agent-runner, but this slot works on openmx. Run the command from its own worktree".
- That refusal is meant (B103 in agent-runner's docs/REFERENCE.md). Its one exception (B785) is a person's yes to a control session's question. I did not work around it.
- `plan ask --project` stores its tasks in the other project's folder, so an answer on this project's card would not find them (read from the code). Not used.

## The task to queue in agent-runner

Kind B. Files: agent_runner/autorelease.py, agent_runner/outcome_release.py, agent_runner/outcome.py, agent_runner/done.py, tests/test_auto_release_unreleased.py, tests/test_task_outcome.py, docs/REFERENCE.md.

> Idle auto release loops in a project with no CHANGELOG.md (openmx, 0.140.3: V173, B175, V174, B176). A release task that rightly makes no release gets a "Fix the release" task after 2 hours. That task lands only a journal, which counts as landed work, so the next idle release is queued.
>
> Cause 1: `landed_since_release` leaves out only the plan folder when it compares with the last tag, so a journal-only landing counts. `nothing_to_release` (B998) looks only at CHANGELOG.md. Cause 2: `done` of a release task always leaves a pending release check, and `check_releases` has no ending for "nothing to release".
>
> Wanted: (a) a landed task whose own changes are only in the plan and journal folders does not count towards an idle release. Judge it per task, not only by the diff from the tag, as a release can change files after its tag (openmx empties RELEASE_NOTES.md). (b) A release task can end as "nothing to release" with a reason; then no pending check is left and no fix task is filed. The default release brief says so.
>
> Check, in a temp repo with a tag, no CHANGELOG.md and idle on: a journal-only landing queues no release; a code landing still does; a release task ended as nothing to release files no fix task after the wait; one ended normally with no release still does. The first and third fail on 0.140.3.

## Left alone

- `idle = true` in runner.toml: the person's choice.
- No empty CHANGELOG.md was added to satisfy agent-runner's check: openmx keeps RELEASE_NOTES.md.

## Not verified

- The loop after a fix: the fix is not written.
- That the next idle release here is another false one. Expected from the code and the repro, not watched in openmx.
