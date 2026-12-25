# T105: Triage the Try these by hand list

## What I did
- The list (.runner/outcome/by-hand.json, not in git) held 12 checks; by_hand_max is 10. Now 10. Edited with the edit tool, as T104 did.
- New since T104: F127 and B179.
- Taken off B179 "Far Glamis bushes with --plants original on a phone's GPU": Vulkan and OpenGL ES match here (below). Players can't pick original plants in the menu, only the command line or the web page's ?args=. The look players see is R106's.
- Merged F126 (stadium look and frame time on a real phone) into F127 (big screen on SX01 in a phone's browser). F127 now also asks for the look and Show FPS.
- Kept 10: F115, F114, B141, F127 (phone); B146 (NVIDIA GPU or Android phone); T47 (own unlocked desktop); F119a (win a race in the original); V169 x2 (Mac app; iPhone and Android apps); B171a (Windows PC, no graphics driver).

## Vulkan against OpenGL ES
- `gl_look.sh` in this folder: main's release build, Radeon 8060S, 640x480. Backend picked with WGPU_BACKEND.
- Far bushes (nat03, lm-bleacher_long pose): mean difference 0.006 of 255; about 3 pixels differ by more than 8.
- Big screens (sx01, centre-s pose): mean difference 0.07 of 255; about 13 pixels differ by more than 8. Same picture by eye.
- Pictures not committed: they are game pictures.
- Commands: `./kit display bash journal/2026-12-25-T105-triage-by-hand-list/gl_look.sh MODS OUT bushes mxvatv_nat03 3234.627,419.6209,2403.515,143.341,-7.595,85 --plants original --foliage original`, and the same with `screen mxvatv_sx01 640,135.3529,640,0,-8,85`.

## Tried
- T47: `hyprctl locked` says true; loginctl's LockedHint says no, which is wrong here.
- The Mac's Tailscale address timed out. The T490 name does not resolve (offline 7 days).
- iPhone 15 Pro not used: only when absolutely necessary.

## Not verified
- The 10 kept checks; none was run in full.
- B179 and F127 on a real phone GPU or browser: this was desktop OpenGL ES on a Radeon, so phone driver faults and frame time would not show.
- The run page's card: hidden until T105 lands. Counted from the file: 10.
- The list is exactly at the limit, so the next check added files another triage.
