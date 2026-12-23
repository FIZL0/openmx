# T100: Triage the Try these by hand list

## What I did
- The list (runner state file .runner/outcome/by-hand.json in the main checkout, not in git) held 11 checks. by_hand_max is 10. It holds 9 now.
- No agent-runner command edits single checks, so the state file was edited with the edit tool, as T98 did.
- Taken off as stale:
  - R75 "Shoot the semi truck's ramp on the phone". F116 answered the question behind it: the ramp is woodsiding2, a 128 x 128 picture on the disc, under the phone's 512 px cap, so its softness is the disc's own detail and not a bug.
    - The match does not depend on the device (research/b78/findings.md, "Ramp matched to its file").
    - The person also asked on 12-05 that the iPhone 15 Pro be used only when nothing else can show it.
- Taken off as covered: T99 "The notice on a physical Windows PC without a working graphics driver". T99 saw the notice for 12 s on Windows 11 in a virtual machine, drawn by the Microsoft Basic Render Driver.
  - A physical PC with no working graphics driver is expected to get the same driver.
  - The game decides by the adapter's type or name (crates/game-render/src/gpu.rs, about line 227).
- Kept 9:
  - F115, F114, B141 (phone).
  - B146 (NVIDIA GPU or Android phone).
  - T47 (the person's own unlocked desktop).
  - B149a and F119a (compare with the original game by eye).
  - V169 x2 (Mac app; iPhone and Android apps).
- No duplicates among them.

## Tried
- T47's check on this desktop: Hyprland still reports "session lock" and the screen is off, so a window there stalls.
  - loginctl's LockedHint says "no", which is wrong here.
  - `hyprctl --instance 0 monitors` is the one to trust.
- The T490, the only shared tool: held by B171a. None of the 9 is a check for it (its Intel check is already T75), so it was not waited for.

## Not verified
- The 9 kept checks; none was run.
- The notice on a physical Windows PC, and the ramp on a phone: dropped, not run.
- The run page's card: the list is hidden until T100 lands and the runner clears the triage mark. Counted from the file: 9.
