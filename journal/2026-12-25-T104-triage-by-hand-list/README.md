# T104: Triage the Try these by hand list

## What I did
- The list (.runner/outcome/by-hand.json in the main checkout, not in git) held 11 checks. by_hand_max is 10. It holds 10 now.
- New since T102: F126 (look and frame time of a stadium map on a real phone).
- No agent-runner command edits single checks, so the state file was edited with the edit tool, as T98 to T102 did.
- Taken off because it was run here: B149a, "MX vs. ATV plants in the port look as bright and as warm as in the original, bush by bush and far off".
  - It was checked with the plant measurement below.
  - 17 of 18 bush crops match. The one that does not match is filed as B179.
- Kept 10:
  - F115, F114, B141, F126 (phone).
  - B146 (NVIDIA GPU or Android phone).
  - T47 (the person's own unlocked desktop).
  - F119a (win a race in the original).
  - V169 x2 (Mac app; iPhone and Android apps).
  - B171a (a real Windows PC with no graphics driver).
- No duplicates among the 10: the phone checks each look at a different thing (near ground detail, 16-Bit Colour, render scale, big screens, the apps starting). None is stale.
- F119a was not tried here. Its own journal says why it needs a person: it takes a top-3 finish in a whole SX04 race, and blind pad presses did not even score a stunt.
- Filed B179: the three far bushes on the dune at the lm-bleacher_long pose are 1.20 times as bright in the port as in the original, and paler by eye.

## How the plants were measured
- Main's release build shot 7 Glamis (nat03) poses, T65's poses, on the GPU with original plants.
- Each pose was shot twice: once as is, and once with a scratch copy of the map whose Env/nat03/Nat03.scn has its EcosystemFile line taken out.
- Pixels that differ by more than 8 are plant (or plant shadow).
- The original's saved shots are read on the same pixels, after lining each crop up by at most 4 px.

## Result
- 18 bush crops: 8 near and 10 far.
- 17 are within 10 percent of the original's brightness (0.93 to 1.09) and within .015 red share.
- The one that is not: the three far bushes on the dune at lm-bleacher_long, 1.20, and paler by eye. Filed as B179.
- Also looked at by eye as side-by-side crops at 3x. Near bushes match, though the port's leaves are crisper.

- How far to trust it:
  - centre-w's near bush reads 1.08, but the rest of its crop reads 0.68. The original's crop has the compass and its white N in it, which the port's shot lacks. The crop needed no shift.
  - The shift is picked to make the original look most like the port, which leans towards a match. No crop moved more than 2 px.
  - Only start had the sun glare problem. In the other six poses the rest of each crop reads 0.92 to 1.13, centre-w's near crop aside.

## Tried first
- Start and live were read against T42's originals (nat03-2026-12-10) first. They read 1.12 to 1.67, bushes and background alike, because those originals show no sun glare.
- The originals from PCSX2's software renderer (nat03-r92-sw) show the glare. Against them, start reads 1.00, 1.00, 1.01.
- live was dropped: its crops do not line up, because the ride had moved.

## Tried
- V169's Mac app: the Mac is online, but its name does not resolve. Its Tailscale address (the way T98 reached it) answers "Permission denied (publickey)" to the key that worked for T98. Not worked around.
- T47: Hyprland still reports "session lock".
- The T490 is offline for 7 days per Tailscale. None of the 10 is a check for it.
- The Android phone (offline 23 days) and the Windows laptop (offline 2 days) are offline.

## Decisions
- The crops are not committed, because they are game pictures.
- The iPhone 15 Pro was not used for the phone checks. It is not to be tested unless absolutely necessary.

## Reproduce
Run from the worktree root. `./kit display` is needed for shoot.sh.

1. Shoot the original plants as is. MODS is the mods folder with the nat03 track. OUT is an empty folder for the picture set:
   `./kit display bash journal/2026-12-25-T104-triage-by-hand-list/shoot.sh MODS WITH_DIR`
2. Make a scratch copy of the mods folder. In its Env/nat03/Nat03.scn, take out the EcosystemFile line. Shoot again with that copy as MODS:
   `./kit display bash journal/2026-12-25-T104-triage-by-hand-list/shoot.sh SCRATCH_MODS WITHOUT_DIR`
3. Measure the bushes. ORIGINAL_DIR is the original shots (out/accuracy/nat03-2026-12-10). SUN_DIR is the software-renderer originals (nat03-r92-sw). SHEET_DIR is an empty folder for the side-by-side crops:
   `python3 journal/2026-12-25-T104-triage-by-hand-list/bushes.py ORIGINAL_DIR SUN_DIR WITH_DIR WITHOUT_DIR SHEET_DIR`

The table in numbers.md is the output of step 3.

## Not verified
- The 10 kept checks; none was run.
- The plants on the software renderer.
- Plants on maps other than Glamis. B149a's fix was made and measured on Glamis only.
- The mask counts plant shadows as plant.
- The run page's card: hidden until T104 lands. Counted from the file: 10.
- The list is exactly at the limit, so the next check added files another triage.
