# R88: free09's paint layers sit off because of the original's table turn

Result: cause found. The port is not changed yet.

## Answer

- The original takes each paint pass's cos and sin of `Angle` straight from its 6000-entry table.
- It uses the entry at or below the angle, with no correction. This is `CurveTable::coarse` in the port.
- The port uses the exact angle.
- So every pass turns a little about the world's origin.
- Turn by pass:
  - Angle 0 (the masks): 0.524 mrad.
  - Angle 30 rad: 0.644 mrad.
  - Angle 45 rad: 0.181 mrad.
- At the camera on free09 (x about 4300, z about 3300) that is 1 to 4.6 ft.
- The masks are not exact, unlike B119 and the task text say. They are turned too. Matrices read out of RAM show it.
- `CenterTerrainScreenSpaceMesh` (pc.c, about line 144648) is not the cause. It only drops whole repeats from the translation. The translations in RAM are whole numbers.
- The (3.7, -1.7) figure was wrong:
  - B119's dump was taken 2 s after its saved state, so the camera had moved.
  - The constant was read at the world's origin, thousands of feet from the drawn ground.
  - That is likely why shifting the port's layers by it made the match worse.

## Check

- Tool: `research/b119/uvfit.py DIR passes.json`, 8 passes per pose.
- Ground: the strip's four corners, kept in the camera object at +0x7d8.
- Pose early (0.3 s after loading B113's slot 43 state):
  - Port off by up to 4.42 ft.
  - Left after the table turn: at most 0.04 ft.
- Pose late (6 s after):
  - Port off by up to 4.57 ft.
  - Left after the table turn: at most 0.42 ft.
- Per-pass mean offsets, late pose, in feet (dx, dz):
  - Angle 0: (-2.03, +2.42).
  - Angle 30: (-2.49, +2.94).
  - Angle 45: (-0.72, +0.94).
- Goal was to explain the offset to within 0.5 ft. Left after the turn, both poses are under that.

## How to redo

- Two poses: `state.p2s` and `dump.gs.zst` each.
  - `KIT_PCSX2=3 ./kit pcsx2 with -- python3 -B research/r88/pose.py OUT`
- `eeMemory.bin`: `research/r87/extract.py`.
- Passes json: `research/b117/passes.py`.
- Offsets: `research/b119/uvfit.py`.
- free09's paint program from the disc: `research/r88/probe.rs` prints it.

## What failed on the way

- Reading the offset from each pass's fitted constant at the origin. It mixed in camera error and gave a different number per frame.
- Matching the dumped frame to camera matrices polled over PINE. None fit within 0.5 ft. The premise was wrong: the masks are not fixed exactly to the world.

## Not verified

- Only free09 and the PS2 original (SLUS-20767) were measured. Other tracks go through the same code by inference.
- Both poses have nearly the same camera heading. The turn about the origin does not need this, and it fit all four corners. It was not tested separately.
- The code that builds the matrix was not read. The table lookup is identified because the matrix values match it at all three angles.
- The change was not tried in the port, so there is no picture comparison.
