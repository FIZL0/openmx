# MD168b — steer bale closed

2026-12-27. Task: `./kit plan MD168b`.

MD168b was reopened when MD224 landed. Nothing was left to build. The only code change is a stale comment on `Rocksbury` in `crates/game-sim/tests/untamed_race_quad.rs`. It said nothing there is solid. It now names the scene's solids (MD198) and the bales.

What struck the quad: the knockable bale TripleBale02. Not the terrain, and not a fixed solid. Found in MD168b's November work (`research/journal/2026-11-17-md168b-steer-bale/`). MD224's capture of the quad record's contact list confirms it (`context/capture/md224/steer.csv`, not committed).

Where each part of the brief is:

- The quad's record against the bale: MD224.
- The response on both bodies: MD246.
- The bale's own frame: MD247.
- The wheel's sweep landing on the bale: MD253.
- The scene's solids: MD198.
- The replay to the end: `untamed_quad_replays_md147_steer` in `crates/game-sim/tests/untamed_race_quad.rs`.

Checked 2026-12-27:

- `cargo test -p game-sim --test untamed_race_quad -- --nocapture`: 8 passed, 0 failed, no skip lines, 3.17 s.
- `steer.csv` has rows 0 to 204. The test replays to 204, the last row.
- The quad's body matches on every well-read row.
- Rows 197 and 198 are bad reads and are skipped, as the November journal says. Rows 199 to 204 are all compared.
- Control: with the bales taken out of that replay (a temporary edit, put back), rows 199 to 204 are all off. Each is 33 to 35 words off. Row 199 is x 441.48 in the capture and 441.02 in the port. So the bale is what makes the replay match.

Tried and failed: none.

## Not verified

Nothing new. The open cases are in MD253's journal and MD224's closing note:

- A wheel striking the world and a bale at once.
- A wheel on another quad's hull.
- A bale woken only by a wheel.

No shell track has knockable bales yet. So this shows in the replay tests, not in the game.

The hazard time from row 255, the stadium wall, is MD198a. It is a separate open task.
