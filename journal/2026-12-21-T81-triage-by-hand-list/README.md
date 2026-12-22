# T81: Try these by hand list, 15 checks down to 9

Result: fixed.

## Where the list lives

- The list is in the runner's state: `/home/rycs/repos/openmx/.runner/outcome/by-hand.json`.
- It is not in git.
- There is no CLI to edit it. The JSON was rewritten by hand with the Write tool.
- The `"triage": "T81"` key was kept. The runner drops it itself once T81 lands, and the list shows again.

## Count

- Before: 15 checks from 14 tasks. Counted from the file. The task text said 11; the list had grown since.
- After: 9 checks.

## What changed

Dropped as stale:

- V167 (Release 0.30.0) "Run the Mac, iPhone and Android apps from the latest release". The later release V168 asks the same.
- T71 flare pictures. Its own line says six pictures and five alphas match, and alpha 90 went to R102. R102 has landed; its fix is queued as B163.

Merged:

- V168's two lines (Mac app; iPhone and Android apps) became one line: "from the latest release".

Moved to agent tasks (a shared tool here can run them):

- B157 "Software renderer speed with far bushes on the T490". The T490 is a runner device. Filed as T84 (low).
- T76 and F121 both wait on the same thing: an original PCSX2 GS dump of MX vs. ATV plants in the fade band. A kit copy of PCSX2 here can take it. Both lines removed; filed once as T85 (low).

Kept for a person (9):

- F115 near detail on a phone
- R75 semi truck ramp on the phone
- F114 16-Bit Colour on a phone
- B141 phone log of render scale rising (iPhone 15 Pro)
- B146 shader cache on an NVIDIA GPU or Android phone
- T47 a glance on the person's own unlocked desktop
- B149a MX vs. ATV plants brightness against the original, by eye
- F119a SX04 camera flashes in the original
- V168 release apps on Mac, iPhone and Android

Why the phone ones stay: they need the real phone or real GPU. An emulator or the Radeon here is not the same.

## Tried and failed

- Nothing.
- The first `plan add` was refused. `--files journal/**` was unquoted, so the shell expanded it. Quoted again, with its own research folder.

## Not verified

- The runner's own count after T81 lands. It reads the list only once the triage key is dropped at merge. Counted by hand: 9 checks, under `by_hand_max` 10.
- The runner might rewrite `by-hand.json` at the same time (a new task's by-hand check landing). If so, a new line may sit beside the 9.
