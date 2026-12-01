# S505 — woken truck out of the nearby search

2026-12-01. Task: `./kit plan S505`.

The last S251 open point: S207 ctruck parts on tick 51, when the rear wheel lands on the truck's f.col.
The original's bike never holds that f.col in its nearby search, so its wheel probe has no owner there.
The port now tries a woken truck's f.col for the wheels only after the bike's nearby search has been
gathered since the wake. S207 ctruck agrees on every lane to the end. Details in the numbered file; its
suffix says whose move it is (FINAL · PART · READY).
