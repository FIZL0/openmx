# P400 — B61's phone check: the mod store logs no 'no runtime for a job'

B61's fix holds on the iPhone 15 Pro.

## What was checked

- Installed main's build on the iPhone 15 Pro.
- Opened the mod store and read the app log.
- Looked for the line "mod store: no runtime for a job".
- B61 saw that line about 24 times on 0.21.0 build 6016 ("Too many open files (os error 24)"), with card previews missing.

## Build

- Main at 974a01bff. B61's commit e2fc2965e is in it.
- Built on omarchy-corsairai with `PATH=$HOME/.cargo/bin:$PATH tools/ios-ipa.sh`. Took 2m33s.
- Copied the .ipa over. Installed it with iFizBox `tools/ui-15.sh P400 install`. Lock P400 taken and released.
- Log first line: "openmx 0.23.0 (974a01bff build 6170, native sim) on iOS".
- Menu shows v0.23.0 · 974a01bff.

## Phone before

- The v0.22.0 release app, build 6054.
- Its log, pulled before installing, also had no such lines. That run was not in the store.

## Store results

- Landscape touch pad: Cross on the title, 5 d-pad downs to Mods, Cross, down to Browse the Store, Cross.
- Tracks tab: waited 15 s. All 8 visible cards had pictures (`store-tracks.jpg`).
- 8 downs scrolled to the Gaithersville…Hudson rows. Their pictures all came.
- MODIFIER (R1) to Trick Packs: the 2 cards (MX vs. ATV Unleashed and Untamed trick packs) show dark, empty preview boxes.
- About 30 track cards were scrolled, not the whole list.

## Log

- Pulled with `ios fsync ... pull` after the run. Copy: `openmx-log-p400.txt`.
- 58 lines.
- `grep -c 'no runtime for a job'` = 0.
- No "mod store" lines at all.

## Phone put back

- The v0.22.0 release's `openmx-ios.ipa` installed again (gh release download).
- CFBundleVersion read back: 6054.

## Not verified

- Whether the two Trick Packs cards should have pictures. The empty boxes may be packs with no preview, or a failed preview. With B61, a failed preview comes back empty without logging. Not looked into.
- Upload side and installs. Not tried. Not asked, and installs would change the phone's mods.

## Next

- None needed for B61.
- If the Trick Packs boxes should have pictures, check the store listing's preview for those two packs.
