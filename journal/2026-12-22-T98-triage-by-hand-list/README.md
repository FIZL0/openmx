# T98: Triage the Try these by hand list

## What I did
- The list (runner state file .runner/outcome/by-hand.json in the main checkout, not in git) held 11 checks when the task was filed and 13 when it started. B174 and B173 had added theirs. It holds 10 now.
- No agent-runner command edits single checks, so the state file was edited directly with the edit tool.
- Taken off:
  - B169 (online ride on a real slow PC, the T490). Same machine and same kind of ride as T95, which waits for the T490. Added to T95 as a note: online too, T490 as guest.
  - B174 (tools/ios-ipa.sh run on a Mac itself). RUN, passes.
    - MacBook Air M3, macOS 15.8.3, Xcode 26.3, commit 6516c232b (task/B174's head, since merged). Built in 2 min 37 s.
    - Case-insensitive search for /Users/, the user name and the checkout folder: 0 hits in every file of the IPA.
    - 1,240 lines have ~/.cargo paths instead.
    - Not compared with an IPA built without the fix. The released 0.33.0 Mac app, older than the fix, has 888 lines with a home folder.
  - B173 (the no-graphics-card notice on real Windows). A Windows virtual machine can check it, so it is now T99, which waits for B173 to land.
- Narrowed V169's Mac app check. Ran the released 0.33.0 Mac app on the same Mac:
  - The dmg's SHA-256 matches SHA256SUMS. The ad hoc signature verifies. spctl rejects it, as expected: not notarized, and the README says so.
  - --version says v0.33.0. A start with no disc opens the disc picker.
  - National01, 4 riders, --race-bot: headless 400 frames, and in a window opened with `open` for 41 s. Both on "Apple M3 (Metal)". Both exited by themselves. Both start-line pictures look right.
  - The Mac was locked, so the window was behind the lock screen. The log says 0 triangles a frame, and its fps numbers mean nothing (1 fps to 25,000 fps).
  - So smoothness, sound (run with --no-sound) and the keyboard still need a person.
  - B170 found the Mac's arrow keys were very likely wrong in 0.33.0. That is fixed on main, so the check now says: on an unlocked Mac, first release after 0.33.0: arrow keys move the menu, race is smooth, has sound.
- Kept 9 checks unchanged:
  - F115, R75, F114, B141, and V169's iPhone and Android install (phones).
  - B146 (NVIDIA GPU or Android phone).
  - T47 (the person's own unlocked desktop).
  - B149a and F119a (compare with the original game by eye).
- No duplicates among them.

## Tried
- `ssh mba` fails to resolve the Mac's name, as in T92 and T94. The Mac's Tailscale address from `tailscale status` works with the same user and key. Used: ssh -o HostName=<address> -o HostKeyAlias=<its usual host name>.
- DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer is needed, since only the command line tools are selected.
- The Mac sleeps and drops off in the middle of work. Use caffeinate.
- `openmx --where` over ssh with no disc remembered did not print. It opened the disc picker and waited. Closed it.
- A second headless ride, after the iPhone build had ended: the Mac dropped off the network during it, so it was cut short. Its log has 11 s of the race at 1280x800: 26 to 50 fps, about 470,000 to 675,000 triangles a frame. The first ride ran beside the build, at 2 to 16 fps, so it says nothing about speed.

## Not verified
- The Mac app's frame rate in a visible window, its sound and its keys.
- First open through Gatekeeper from a browser download. curl sets no quarantine flag.
- The Mac-built IPA on a phone.
- The 9 kept checks.
- The T490 is still offline.
- The list is at exactly 10. The next check added makes it 11 and queues another triage.

## The Mac afterwards
- The work folder, the disc copy and the game's own data folder (it did not exist before) are removed; checked. Cargo's download cache there keeps the crates the build fetched.
