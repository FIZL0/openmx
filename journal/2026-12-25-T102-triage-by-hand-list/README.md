# T102: Triage the Try these by hand list

## What I did
- The list (.runner/outcome/by-hand.json in the main checkout, not in git) held 11 checks. by_hand_max is 10. It holds 10 now.
- No agent-runner command edits single checks, so the state file was edited with the edit tool, as T98, T100 and T101 did.
- Taken off as a duplicate: V172 "Start the 0.34.0 builds on a Mac, an iPhone and an Android phone".
  - V169's two checks already ask for the Mac app and the phone apps of the newest release.
  - Those two now name 0.34.0 or newer, and the phone one also says to start the apps, so nothing V172 asked is lost.
- Kept 10:
  - F115, F114, B141 (phone).
  - B146 (NVIDIA GPU or Android phone).
  - T47 (the person's own unlocked desktop).
  - B149a and F119a (compare with the original game by eye).
  - V169 x2 (Mac app; iPhone and Android apps).
  - B171a (a real Windows PC with no graphics driver).

## Tried
- T47 on this desktop: Hyprland still reports "session lock" and the screen is off.
- V169's Mac app: `ssh mba` does not resolve, and Tailscale lists the Mac as offline (last seen 4 minutes before).
- B146: this machine and omarchy-desktop both have AMD cards. Tailscale lists the Android phone as offline for 22 days.
- The T490, the only shared tool: "Could not resolve hostname", offline for 7 days. None of the 10 is a check for it.

## Not verified
- The 10 kept checks; none was run.
- The run page's card: hidden until T102 lands. Counted from the file: 10.
- The list is exactly at the limit, so the next check added files another triage.
