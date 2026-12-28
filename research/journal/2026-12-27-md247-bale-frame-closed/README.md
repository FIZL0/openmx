# MD247 — bale frame closed

2026-12-27. Task: `./kit plan MD247`.

MD247 was reopened when MD253 landed. Nothing was left to build. This session changed no code. It checked main against the brief.

Where each part of the brief is:

- The bale's record pass, the mirrors on the quad's list after the quad's own hits, and the frame order: MD247's November work (`KnockFrame`, `record_among` in `crates/game-sim/src/quad.rs`). The order is in `research/oracle.txt`, note `# MD247`.
- Resolution of the quad's hits on the bale: MD246.
- The body's step with gravity: the props world's step, after the quad's world step (same `# MD247` note).
- Rocksbury with bales and the replay to row 204: `bales` and `untamed_quad_replays_md147_steer` in `crates/game-sim/tests/untamed_race_quad.rs`. MD253 finished them. It added the wheel's sweep onto the bale.

Checked 2026-12-27:

- `./kit display cargo test -p game-sim --test untamed_race_quad -- --nocapture`: 8 passed, 0 failed, no skip lines, 1.11 s. The captures and the untamed_atv pack were present.
- The replay compares the quad's body on every well-read row to 204.
- It compares the bale's body on rows 199 to 204. All words match except the w of its rates. The original takes that word from an unwritten stack word, and nothing reads it.

Tried and failed: none.

Not verified: nothing new. The open cases are those in MD253's journal under Not verified: a wheel striking world and bale at once, a wheel on another quad's hull, and a bale woken only by a wheel.

No shell track has knockable bales yet. So this shows in the replay tests, not in the game, as MD253's journal says.
