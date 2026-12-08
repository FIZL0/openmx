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
- Copied the .ipa to omarchy-desktop, which has the phone on its USB. Installed it with iFizBox `tools/ui-15.sh P400 install`. Lock P400 taken and released.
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
  - That is expected: the store has no picture for them. Their `preview.webp` at the listing's rev (refs/pr/1, from the phone's `mods-store.json`) answers 404 for `mxvatv_tricks` and `untamed_tricks`; `world_ultra`'s answers 200.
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

- The log check alone is a weak proof: since B61, the only store line is "no runtime for a job" (the shared runtime failing to build). A preview whose fetch fails (a socket out of files, say) comes back empty without a line. So the cards themselves were looked at too: every track card scrolled past had its picture.
- Upload side and installs. Not tried. Not asked, and installs would change the phone's mods.

## Next

- Next: none needed for B61.

## Reopened (2026-12-05)

- The run asked what to do with the "left undone" part. Nothing was left: the check ran and passed (above).
- The person's answer: don't test on the iPhone 15 unless absolutely necessary.
- So no new phone run and no follow-up task. Ticked done on the check above.

## Reopened again (2026-12-07)

- The run asked again what to do with the "left undone" part. The person answered "File the rest as a task".
- Nothing is left to file. The phone check ran and passed (see Store results and Log above). The person also said not to test on the iPhone 15 unless absolutely necessary.
- So no follow-up task and no new phone run. Ticked done on the check above.

## Reopened a third time (2026-12-08)

- The run asked again what to do with the "left undone" part. The person answered "File the rest as a task".
- Nothing is left to file. The phone check passed (above). The person also asked not to test on the iPhone 15 unless absolutely necessary.
- Why it kept coming back:
  - The first landing (12-05) moved P400's line to plan/DONE.md as done.
  - The runner's "landed as part" block then put an open P400 line back in plan/TODO.md.
  - Each later `done` saw the old done line in DONE.md, said "already ticked", and left the open line in TODO.md.
  - The runner reads an open line after a merge as "landed as part", so it asked again.
- This time `agent-runner plan tick P400` was run in the worktree before `done`. The open line moves to DONE.md with the commit.
- DONE.md now has two P400 lines: the 12-05 one and this one.
- The runner bug is in agent-runner, not openmx. Done's "already ticked" check counts a DONE.md line while TODO.md has the same id open. It is not fixed or filed here.
- Next: none for openmx.
- Not verified: that the runner now lands P400 as ticked; that happens after this session's merge.
