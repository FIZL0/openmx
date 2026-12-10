# T34: fresh free09 GS dump of the paint layers, after B123

Result: the software paint path now matches the original within 0.04 ft. The GPU ground shader does not. It is still up to 4.42 ft off, because it turns by the exact angle. Filed B147 to fix it.

## Answer

- The software path matches the original within 0.04 ft on every paint pass.
- The GPU ground shader is still off, up to 4.42 ft.
- The cause is the same table turn R88 found. The GPU shader does not copy it.
- What players see on free09 is still off until B147 lands.
- The game draws the ground on the GPU by default.
- Disc maps in a world (`splat_passes_wgsl`) turn by the same exact angle in the code. Not measured.

## What was done

- Took two fresh one-frame GS dumps of the original.
  - Copy: PCSX2 copy 3, from B113's slot 43 state (copy 2).
  - Poses: early (0.3 s) and late (6 s).
  - Command: `KIT_PCSX2=3 ./kit pcsx2 with -- python3 -B research/r88/pose.py OUT`
  - The script removes copy 3's slots 43 and 44 again.
- Ran `research/r87/extract.py` and `research/b117/passes.py` on each dump.
- Ran R88's model check, `research/b119/uvfit.py`.
  - Early pose, 8 passes: at most 0.04 ft left after the table turn. Port before B123: worst 4.42 ft.
  - Late pose, 6 passes: 0.00 ft left after the table turn.
- New: `research/t34/probe.rs`.
  - Prints the port's pass numbers for free09, read off the disc (`Splat::load`).
  - Per pass: scale, Angle, the software (sin, cos) from `Pass::turn`, and the GPU shader's from `angle.sin_cos()` in `ground_wgsl.rs`.
  - Run it: copy to `crates/game-render/tests/zz_t34_probe.rs`, then `cargo test -p game-render --test zz_t34_probe -- --nocapture > probe.txt`, then delete the copy.
- New: `research/t34/compare.py DIR passes.json probe.txt`.
  - Prints feet off per pass, for both paths, at the strip's four corners.

## Table: early pose

Mean dx, dz, then worst. Feet.

- Angle 30, scale 0.01 and 0.02:
  - Software: (0.00, 0.00), worst 0.04.
  - GPU: (-2.46, +2.77), worst 4.42.
- Angle 0 (the masks):
  - Software: (0.00, -0.00), worst 0.04.
  - GPU: (-2.00, +2.25), worst 3.60.
- Angle 45:
  - Software: (-0.00, -0.00), worst 0.04.
  - GPU: (-0.69, +0.78), worst 1.25.
- Late pose: software worst 0.00 ft. GPU matches early (4.42, 3.59, 1.24).

## Port's sin and cos

- Angle 30:
  - Software (sin, cos): (-0.9881308, 0.15361476).
  - GPU: (-0.9880316, 0.15425146).
- Angle 0:
  - Software: (-0.00052380556, 0.9999998).
  - GPU: (0, 1).
- Angle 45:
  - Software: (0.85080826, 0.52547616).
  - GPU: (0.8509035, 0.52532196).

## Not verified

- No picture comparison. The port's frame was not set against the original's frame. The check compares texture mapping numbers, which is what the offset is.
- Only free09. Other tracks are inferred.
- Both poses have nearly the same camera. The late pose camera barely moved, with strip corners within about 6 ft of the early pose.

## Where the dumps are

- `context/t34/early/` and `context/t34/late/` in the shared context (`~/repos/openmx/context`): `state.p2s`, `dump.gs.zst`, `eyes.json`, the pass json, and `probe.txt` beside them.
- Every draw into the paint target that is one strip of four corners was compared, the masks (Angle 0) too. `compare.py` leaves out the rest and counts them (early 10, late 12): the screen-space meshes (roads and the like), with dozens to thousands of vertices each, as `uvfit.py` lists.
- The late dump holds 6 such strips, not 8. Not looked into; R88's `uvfit.py` finds the same 6.
