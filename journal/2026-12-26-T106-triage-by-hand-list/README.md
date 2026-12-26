# T106: Triage the Try these by hand list

## What I did
- The list (.runner/outcome/by-hand.json, not in git) held 11 checks; by_hand_max is 10. Now 9. Edited with the edit tool, as T105 did. No agent-runner command edits single checks.
- New since T105: MD260.
- Taken off: MD260 "save a track in MXA Track Studio and ride it". It duplicates MD259, which already asks for a real .mxatrack under Needs you. MD259 got a note to look at the ground texture, props and stadium too, so nothing is lost.
- Merged F114 (16-Bit Colour on a phone) into F115 (free09's near detail in the world on a phone). One ride in the world "MX Unleashed: the freeride maps": stop in Bridgeport (free09), look at the near ground, then turn 16-Bit Colour on in the pause menu. Both already passed in headless chromium with WebGL2 (T73, T74); only a real phone is left. The new wording says what to see.
- Kept 9: F115 with F114 (phone); B141 (iPhone 15 Pro log); F127 (phone browser); B146 (NVIDIA GPU or Android phone); T47 (own unlocked desktop); F119a (win a race in the original); V169 x2 (Mac app; iPhone and Android apps); B171a (Windows PC, no graphics driver).
- Why 9 and not 10: at exactly 10 the next check filed another triage each time (T104, T105). This leaves room for one.

## Tried
- T47: `hyprctl locked` says true (session lock), so a window there stalls.
- omarchy-desktop over ssh: no answer in 20 s. T102 found it has an AMD card, so no use for B146.
- The T490 is shown as missing by the runner, and none of the 9 is a check for it.
- iPhone 15 Pro not used: only when absolutely necessary.
- The Mac was not tried again: T104 was refused its key and T105 timed out.

## Not verified
- The 9 kept checks; none was run.
- The new F115 steps were not walked through on a phone. Map and world names are from crates/openmx/src/menu.rs.
- The run page's card: hidden until T106 lands. Counted from the file: 9.
