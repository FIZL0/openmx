# 1 — the phone lists the trick pack (FINAL)

Task B51b1. 2026-12-04.

## Result

- The pack `mxvatv_tricks` lists on the phone after Reload.
- Nothing refuses it. No fix was needed in `crates/openmx/src/trick_packs.rs`.
- The pack is not used yet. The Tricks row is Original and the pack's switch is Off. That is B51b2.

## Setup

- iPhone 15 Pro, on the USB of omarchy-desktop.
- Driven with iFizBox `tools/ui-15.sh`: lock B51b1, then unlock.
- App: openmx 0.21.0, build c52635c6b, build number 6016, made 12-03.
- That build is before B51's merge. Its Reload already read trick packs. B51 only moved that code into `mod_kinds`,
  so the phone build reads trick packs on Reload the same way.
- Before: the phone's Documents had no `mods/tricks` folder. Only `tracks/world_mxvatv`, `world_ultra`, `music`
  and `cache`.

## Steps

- Title, then Mods, then Browse the Store.
- MODIFIER (the touch pad's R1) moves to the Trick Packs tab.
- Cross on "MX vs. ATV Unleashed tricks".
- "Load the new mods?" appears, then Reload.

## Log

Read from `openmx-log.txt`, pulled with ios fsync:

- `mod store: installing mxunleashed/mxvatv_tricks (refs/pr/1, 1436224 bytes)`
- `mod store: mxunleashed/mxvatv_tricks: Ok("MX vs. ATV Unleashed tricks")`
- `mods: 0 tracks, 2 worlds`
- No `tricks:` line. The front end prints `tricks: <why>` only for a pack it cannot read
  (`trick_pack_rows` in `crates/openmx/src/main/mods_front.rs`). None means the pack was read.

## After

- `Documents/mods/tricks/mxvatv_tricks/` is on the phone, with its `Rider/`, `Anim/*.mot` and other files.
- The store card says Installed. The status line says "Mods reloaded".
- Settings, Ride tab: Tricks = Original. A row "MX vs. ATV Unleashed tricks  Off" is listed.

## Side finding: too many open files

- Opening the store logged `mod store: no runtime for a job: Too many open files (os error 24)` 24 times.
- Cause: each store job starts its own thread with its own tokio runtime (`spawn` in `crates/openmx/src/modstore.rs`,
  about line 807). Many preview jobs at once pass the app's open-file limit on iOS.
- Effect: those jobs fail. The trick pack cards showed no picture (not checked whether they have one to show).
- Filed as a follow-up: plan id B61.

## Put back

- The pack was removed through the store: Square, then "Removed MX vs. ATV Unleashed tricks".
- The app was left on the title menu.
- The phone lock was given back.

## Input notes

- Tapping menu rows or the store's tab names does nothing.
- Only the touch pad's d-pad, Cross, Circle, Square and MODIFIER (R1) drive the menus.

## Not verified

- The phone ran 0.21.0, from before B51's merge. It was not a build of main with B51.
- Not checked on a build with B51. No newer iOS build exists yet. The reload path for trick packs is the same code in both.
- The Android and web builds were not checked.

## Next

- B51b2: make a new trick pack reachable from the Tricks row.
