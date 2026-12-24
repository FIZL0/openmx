# T101: Triage the Try these by hand list

## What I did
- The list (.runner/outcome/by-hand.json in the main checkout, not in git) held 11 checks. by_hand_max is 10. It holds 10 now.
- New since T100, which left 9:
  - B171a: a real Windows PC with no graphics driver, Seneca Butte with 4 riders, about 4 fps.
  - B159: the releases page lists 0.30.0.
- No agent-runner command edits single checks, so the state file was edited with the edit tool, as T98 and T100 did.
- Taken off as run here:
  - B159 "open openMX's releases page on GitHub on your own device; 0.30.0 is listed with its downloads".
  - Checked signed out with curl on 2026-12-24: the v0.30.0 release page answers 200, and each of its 11 files answers 200 with its size.
  - gh says published 2026-12-11, not a draft.
- Kept 10:
  - F115, F114, B141 (phone).
  - B146 (NVIDIA GPU or Android phone).
  - T47 (the person's own unlocked desktop).
  - B149a and F119a (compare with the original game by eye).
  - V169 x2 (Mac app; iPhone and Android apps).
  - B171a (its fps depends on the PC's own processor and was only measured in a VM).
- No duplicates among them.

## Tried
- T47 on this desktop: Hyprland still reports "session lock" and the screen is off.
- The T490, the only shared tool: `agent-runner device ssh t490` fails with "Could not resolve hostname". None of the 10 is a check for it (its checks are already T75, T84, T95).

## Not verified
- The 10 kept checks; none was run.
- The releases page on a person's own device: dropped, seen only from this machine.
- The run page's card: hidden until T101 lands. Counted from the file: 10.
- The list is exactly at the limit, so the next check added files another triage.
