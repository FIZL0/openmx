# Lessons

What agents learned, one per line, shown in a brief whose task names the same files. `plan lesson add "TEXT" --files …`, `plan lesson list`, `plan lesson drop ID "why"`.
- Laf4c93 Never run your own cargo test while agent-runner done runs its gate: disc_worlds' world_mxu_free test counts cached builds in mods/cache/stitch and reds when two runs build at once. | files: crates/openmx/tests/disc_worlds.rs
