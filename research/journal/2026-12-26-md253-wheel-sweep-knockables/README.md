# MD253 — wheel sweep knockables

2026-12-26. Task: `./kit plan MD253`.

The quad's front-left wheel now strikes a knockable bale in Untamed (SLUS-21701), as the original does.
The port sweeps the four trigger segments against each knockable with the bale's own frame. A struck
bale wakes after the quad's step, before its own props step. At tick 197 the wheel stands on the bale's
body, and the quad's body matches the original bit for bit through row 204. The bale's body matches too,
except one word (rates' w), which nothing reads.

The journal for MD247 said the ride was blocked on this. The replay now runs to row 204, not 196.

Code: `crates/game-sim/src/quad.rs` (`AmongKnocked`, a `Sweep` wrapping `OnWorld`). Tests:
`crates/game-sim/tests/untamed_race_quad.rs`.

What the original does, read off the interpreter on MD147's spawn image with MD224's steer rows:

- The contact distributor clears the quad's `+0x144c` and runs the trigger probe's search over the
  nearby list.
- Tick 197, all four substeps: one contact, the left front wheel's, on the bale's collidable. The owner
  is the bale's record. Ticks 198 to 204 have no wheel contacts.
- The bale's collidable has two touch listeners. The search calls both, and the distributor then calls
  both again. The first wakes the bale. The second is the prop cluster's: it wakes the cluster's props, but
  only when the cluster's `+0x30` is not 0. It is 0 on all 21 clusters in the spawn image, so it wakes
  nothing here.

Reads to trust:

- The interpreter's original equals MD224's capture bit for bit on every well-read row.
- MD147's own `steer.csv` rows 196, 197 and 198 are bad reads. In MD224's, row 197 is a bad
  read, and on row 198 the bale's body was read mid-tick (the quad's was fine).

## Tried and failed

- The first test runs passed in 0.07 s because every test skipped. This slot lacked the git-ignored
  `mods/machines/untamed_atv`. It was copied from another slot.
- The probe first read the listener list at `+0x134`. It is at `+0x138`. Its normals and points were
  swapped too.
- Calling the listener in the interpreter needs `$gp` set to `0x003fd070`.

## Not verified

- A wheel segment that strikes both the world and a bale. The port keeps the nearer point by distance, as
  `RecordAmong` does. No capture has this case.
- A wheel on another quad's hull. It is not swept. Bodies without their own frame are left out on purpose.
  No capture checked this.
- How a bale moves on a tick when only a wheel wakes it. The port follows the order read from the code:
  the records' clears and passes, the quad's step (the wheel wakes it here), then the props' step, so it
  moves that tick with an empty contact list. On tick 197 the quad's rays had woken it first, so no replay
  covers this; the test checks only that it wakes.
- No shell track has knockable bales yet. The sweep runs only in the replay tests, not in the game.
