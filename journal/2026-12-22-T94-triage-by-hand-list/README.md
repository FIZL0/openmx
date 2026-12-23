# T94: Triage the Try these by hand list

## What I did
- The list (runner state file .runner/outcome/by-hand.json in the main checkout, not in git) held 11 checks. [run] by_hand_max is 10. No agent-runner command edits single checks, so the state file is edited directly with the edit tool.
- Moved B167's check to a new task, T95, which waits for the T490.
  - The check: race National01 with 4 riders on a slow PC, Show FPS on, stays well above 2 fps. B167 could not reach the T490, so it measured under a CPU quota instead.
  - T95 builds main before B167 and main now, copies both to the T490, and rides the same race on each.
  - Its Windows half is noted on T93.
- Kept 10 checks:
  - F115, R75, F114, B141 (phone).
  - B146 (NVIDIA GPU or Android phone).
  - T47 (the person's own unlocked desktop).
  - B149a and F119a (compare with the original game).
  - V169 x2 (Mac; iPhone and Android).
- F114 stays on the list. T74 passed 16-Bit Colour in the WebGL2 web build in headless chromium, but T74 lists phones as not verified.
- T47 stays. The desktop is locked now (Hyprland reports "session lock", screen off).
- B149a stays. Its journal measured only one Glamis pose. The check asks for bush by bush and far off.
- No duplicates or stale checks found among the 11.
- Result: 10 checks on the list.
- T93 may add a Windows check when it ends. That would bring the list to 11 again.

## Tried
- `agent-runner device ssh t490`. It failed: "Could not resolve hostname omarchy-tp". tailscale: offline, last seen 4 days ago. ping timed out.
- ssh mba for the Mac app. It did not resolve. tailscale: offline, last seen 10 minutes ago.

## Not verified
- The race on the T490. The T490 is offline. T95 runs it.
- The run page's Try these by hand card after the runner re-reads the file.
- None of the 10 kept checks was run. They need a phone, a Mac, an NVIDIA GPU, the person's own desktop, or the person's eye.
