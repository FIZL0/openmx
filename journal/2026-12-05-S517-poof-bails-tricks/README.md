# S517 — a poof or a teleport bails the trick combo, points-wise

User 2026-12-05: 'poofing and teleporting should bail our tricks … points wise'.

## What the original does

Not disassembled afresh. The port already records it (S79, the chord in `Rider::frame_among`):
the original's reset request ends the rider's jump first, which is the score manager's wreck —
the open combo is lost, nothing banked, whether or not the put-back follows. So the original's
poof already bails; the port matched that for an **open** combo.

## What was wrong

- **The crash lockout (P243, the port's own, on in the app).** A landed combo waits a second
  in `Score::pending` before it banks. The chord, the wreck reset, the wreck page's put-back and
  the machine switch (M key, pause menu) all used `Score::wrecked`/`aborted`, which never touched
  `pending`: land a trick, poof within a second, and the points still went on.
- **Marker teleports (P88, the port's own).** `Rider::teleported` reset the trick machine but not
  the score: the combo stayed open and banked on the next landing.
- MX vs. ATV's 360 / front flip watch (`ride.tricks.spin`, `front_watch`) survived a chord
  put-back and a teleport (a marker's kept ride can even carry one), so it could come round and
  score after the poof.

## What I did

- `Rider::trick_lost` now calls `Score::crashed` (the bail with the lockout's bank too).
- `Rider::teleported` (both teleports, and the plane→bike switch's spot) calls `trick_lost`.
- The chord put-back, the wreck reset's put-back and the wreck page's put-back call
  `Score::crashed`; the chord also clears the 360 / front flip watch.
- The HUD needed nothing: its tracker shows a lost combo when the combo closes with no bank and
  nothing settling.
- Tests: `crates/openmx/tests/poof_bails_tricks.rs` — real trick presses on the thrown stock bike,
  lockout up: clean landing scores; chord mid-trick, chord inside the lockout window, marker
  teleport, teleport to a riding player and to a still spot all bank nothing and show the bail.

Decision: a poof inside the lockout second after a clean landing loses that landing's points.
The brief says "drop the running combo and its unbanked points as a bail does", and a bail with
the lockout drops the waiting bank.

## Not verified

- The original's poof was not re-checked in the SLUS disassembly; I relied on S79's finding.
- Teleports were tested through the `Rider::teleport`/`teleport_to` calls the markers' Up makes,
  not through the d-pad marker UI.
- Not tried in the running app or online.
