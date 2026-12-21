# T72: triage the "Try these by hand" list

Result: the list now holds 9 checks. The limit is 10 (`[run] by_hand_max`). Before, it held 19.

## Why

- The list had 18 checks at brief time. It had 19 when I edited it, because T67, T36 and R98 were added since.
- That is over `by_hand_max` (10).

## Where

- The list is `.runner/outcome/by-hand.json` in the main checkout.
- It is runner state, not git.
- There is no runner command to edit single checks, so it was edited directly.
- A copy of the list from before the edit was kept outside the repo.

## What changed

### Dropped as stale

- B118 and B128 ("try it again: the release bug"). Releases 0.25.0 to 0.30.0 have all been published since (`gh release list`).
- Their bug was "no release appeared after the merge"; releases appeared after each since, so the bug is gone.
- B139 (pages.yml survives Valve's registry being down). The pages workflow has passed many times since, latest on 12-21 (`gh run list`).
- V154 and V155 (release device checks). They duplicate V167 and are for older releases. V167 is kept as "the latest release".

### Dropped

- T36 (Pages deploy retry path). It only runs when a first deploy fails. Forcing that breaks the live site. A person cannot try it by hand either.

### Merged

- B143 into B146. Same shader cache read count, other GPUs.
- F119 into F119a. SX04 camera flashes in the original.
- T69 into B149a. MX vs. ATV plant brightness against the original.

### Split off as check tasks an agent can run here

- T73: F115's near detail on WebGL2, headless chromium.
- T74: F114's 16-Bit Colour in the web build, headless chromium.
- T75: B146's shader cache reads on Intel, on the shared t490. Tried to run it here after review: the t490 was offline (ssh: could not resolve omarchy-tp; tailscale shows it offline, last seen 3 days ago), so T75 stays queued. The check only rides the openmx binary headless (--track free06 --players 4 --frames 60 --timings) and reads its 'after the first frame' line.
- T76: T67's GS dump for plant fade AREF.
- T77: R98's GS dump for a BellStretch.psm TEST row.
- The phone halves of F115 and F114 stay on the list.

## Kept for a person (9)

- free09 near detail on a phone.
- Semi truck ramp on the phone.
- 16-Bit Colour on a phone.
- iPhone render scale log.
- Shader cache reads on NVIDIA or Android.
- A glance at the game on the desktop at 1600x720.
- MX vs. ATV plant brightness against the original.
- Camera flashes in a won SX04 race in the original.
- The latest release's Mac, iPhone and Android apps on a device.

## Not verified

- How the run page shows the shorter list. The list is hidden while T72 is open. It shows again once T72 lands.
- The list still held 9 checks, with the triage mark T72, when re-read after the review.
- T75's Intel shader cache read count: the t490 was offline.
