# MD224 — steer bale closed

2026-12-27. Task: `./kit plan MD224`.

MD224 was reopened when MD247 landed. Nothing was left to build. This session changed no code. It checked main against the brief.

Where each part of the brief is:

- Capture of steer with the quad's and the bale's records, lists and the bale's body: `context/capture/md224/steer.csv` (not committed). Recipe in `research/journal/2026-11-17-md224-md168b-steer-bale/`.
- The quad's record against a knockable body: `Knockable`, `RecordAmong`, `Ride::record_among`, `Ride::step_among` in `crates/game-sim/src/quad.rs` (MD224, November).
- The response on the two bodies: MD246. The bale's own frame (wake, pass, step): MD247. The wheels: MD253 (`AmongKnocked`).
- Rocksbury with its bales and the replay to the end of `steer.csv`: `bales` and `untamed_quad_replays_md147_steer` in `crates/game-sim/tests/untamed_race_quad.rs`.

Checked 2026-12-27:

- `./kit display cargo test -p game-sim --test untamed_race_quad -- --nocapture`: 8 passed, 0 failed, no skip lines, 2.21 s.
- Both `steer.csv` files (md147 and md224) have 205 rows, 0 to 204. Row 204, where the replay stops, is the capture's last row.
- The quad's body matches on every well-read row.
- The bale's body matches on rows 199 to 204, except the w of its rates. Nothing reads that word.
- Bad reads are skipped. Row 197 is one. On row 198 the bale's body was read mid-tick.

Tried and failed: none.

## Not verified

Nothing new. The open cases are in MD253's journal: a wheel striking world and bale at once, a wheel on another quad's hull, and a bale woken only by a wheel.

No shell track has knockable bales yet. So this shows in the replay tests, not in the game.
