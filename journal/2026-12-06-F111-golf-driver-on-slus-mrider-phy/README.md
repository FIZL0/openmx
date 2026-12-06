# F111 — The golf cart's driver rides on SLUS-21104's own mrider.phy

Result: done. The car pack now carries SLUS-21104's `mrider.phy`, and the golf cart's driver rides on it when the pack is built.

Next: land openmx-mods branch `openmx-F111` (and `openmx-F102` under it) on openmx-mods main, and push `openmx-F111` to origin.

## What I did

- openmx-mods (other repo), new branch `openmx-F111` off `openmx-F102`. Commit 9101fd1, "import-atv: the car pack carries SLUS-21104's mrider.phy (openmx F111)".
  - `tools/import-atv/src/cars.rs`:
    - New const `DRIVER_BODY = "Rider\\Anim\\mrider.phy"`.
    - The car pack build copies it off the PSR, where it sits loose (16924 bytes), to its PSR path.
    - When it is missing, a todo line says the golf cart's driver rides on MX Unleashed's.
  - `tools/import-atv/tests/disc.rs`: the car pack test checks `Rider/Anim/mrider.phy` is there, 16924 bytes.
- openmx: new test `crates/openmx/tests/mxvatv_golf_driver.rs::mxvatv_golf_driver_rides_on_slus_21104s_mrider_phy_in_the_shell`.
  - It rides free09 headless for 90 ticks.
  - The tape holds Cross, switches into the golf cart at tick 30, and uses `--mxvatv-car golfcart`.
  - It checks the log line ends "on SLUS-21104's mrider.phy off mxvatv_cars".
  - Where context has `mxvatv-ps2/md37a/mrider.phy`, it also checks the pack's file has the same bytes.
- No shell code change. F110 already reads the pack's `Rider\Anim\mrider.phy` first.

## Checks

- `DISCX_ISO=~/repos/openmx-mods/iso cargo test -p import-atv --release --test disc -- --ignored the_car_pack`: pass. The modcheck byte for byte matches the disc, and openmx reads it back.
- Built the pack with `import-atv cars --disc <MX vs. ATV iso> --out mods/machines` into the worktree. `Rider/Anim` has the four steer clips and `mrider.phy` (16924 bytes).
- `cargo test -p openmx --release --test mxvatv_golf_driver`: 3 pass.
  - The shell said "mxvatv golf cart: the driver is the riding body in five boxes, on SLUS-21104's mrider.phy off mxvatv_cars".
  - The pack bytes equal MD37a's copy.
  - Old tests unchanged: pelvis 0.001 ft, limbs 0.371 ft.
- The scratch pack was moved out of `mods/` before the gate. The gate's other car tests skip as before.

## Tried that failed

- `git push` of openmx-mods branch `openmx-F111` is refused by this session's git fence hook ("no git push here").
- The commit exists only in `~/repos/openmx-mods`, as local branch `openmx-F111`.

## Not verified

- The new shell test skips in the gate, and on any checkout without a rebuilt `mxvatv_cars` pack in `mods/machines/`. `mods/` is not in git. It passed here with a scratch pack.
- Players' packs built before this need a rebuild with import-atv to get the file. Until then the driver keeps riding on MX Unleashed's `mrider.phy`, and the log says so.
- How the driver looks on the new springs was not shot or watched. Only the log line and the existing seat tests were checked.
- openmx-mods: only import-atv's tests were run (`cargo test -p import-atv --release`: all pass, every real test there is an ignored disc test; the car pack's disc test passed). The rest of the openmx-mods workspace was not run: nothing else changed.
