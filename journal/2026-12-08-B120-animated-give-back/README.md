# B120 — iPhone crash after locking the phone mid-ride

- **Bug:** On the phone (0.27.0 build 6670), locking mid-ride and unlocking panicked at `texture_frames.rs:32`, index out of bounds, len 0. It came right after the "away: gave back ... models" line.
- **Cause:** `Renderer::give_back_models` cleared the materials but kept the list of animated materials. `set_texture_clock` then indexed a material that was gone.
- **Reproduced:** yes.
  - New test `an_animated_material_given_back_plays_again_when_it_comes_back` in `crates/game-render/tests/give_back.rs`.
  - It uploads a 3-frame crowd (like a supercross stand's `.atm`), gives back models, runs the texture clock, then uploads again.
  - On main's code it panicked at the same place as the phone (`texture_frames.rs:32:40`, len 0). See `before.txt`.
  - After the fix it passes. See `after.txt`.
- **Fix:**
  - `give_back_models` now clears the animated list too.
  - `forget_assets` (a new ride) had the same stale list. It clears it too.
  - Materials made again go through the same path that animates them (`materials.rs` calls `animate_material` when a material is made). So animations come back by themselves.
  - The test checks `animated_materials()` is 1 again after the upload.
- **Tried and failed:** nothing.
- **Not adding a bounds guard in `set_texture_clock`:** after a give-back, the stale ids could name a different material. A guard would hide wrong frames rather than fix them.

## Not verified

- Not tried on the iPhone itself. The brief and the user's notes say to avoid iPhone 15 testing unless needed. The headless test reproduces the phone's exact panic.

Next: none.
