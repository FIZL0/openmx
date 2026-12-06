# S517 — a poof or a teleport bails the trick combo, points-wise

User 2026-12-05: 'poofing and teleporting should bail our tricks … points wise'.

## What the original does

Already on record, not disassembled again: P243's journal
(`research/journal/2026-10-30-p243-crash-lockout/1-crash-lockout-FINAL.md`) read the SLUS
`0x0027b6e0`, the card's wreck, called from both the wreck entry and the **reset request**: it
fails the scoring node and closes an open combo unbanked, and never touches the total. S79's
comment on the chord in `Rider::frame_among` says the same. So the original's poof already bails
an open combo, and the port matched that. The original has no lockout, so a bank waiting out the
lockout is the port's own case. It is treated as a crash treats it.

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

- The original's poof was not disassembled again; I relied on P243's reading of `0x0027b6e0`.
- No new test for the wreck reset's put-back, the wreck page's put-back or the machine switch
  with a bank waiting. The wreck already clears it first. The switch mid-trick is covered by
  `switch_trick.rs`.
- Teleports were tested through the `Rider::teleport`/`teleport_to` calls the markers' Up makes,
  not through the d-pad marker UI.
- Not tried in the running app or online.
