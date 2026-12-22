# T92: Triage the Try these by hand list

## What I did
- The list (runner state file .runner/outcome/by-hand.json in the main checkout, not in git) held 11 checks. [run] by_hand_max is 10. agent-runner has no command to edit single checks, so I edited the file itself.
- Dropped T90's check "web run of the code before B165, to see this check go red."
  - Why: it is a machine check, not a person's. It needs a second web build of main before c67463ff6 plus headless chromium.
  - It is also covered. B165's native before-shot already showed the spike (50.09), and web.rs includes main.rs, so the web path runs the same code.
- Reworded V169's two checks (Mac app on a Mac; iPhone and Android apps on a phone) to name the latest release (0.33.0 or newer).
  - Why: V169 was 0.32.0. V170 (0.33.0) supersedes it, so trying the old build is stale.
- Kept the other 8 checks as they are. Each needs a phone, the person's own desktop, an NVIDIA GPU or an Android phone, or a by-eye compare against the original game.
- No duplicates among them. The four phone checks look at different things: near-ground detail, semi truck ramp, 16-Bit Colour, and render scale log.
- Result: 10 checks on the list.
- The "T92" triage mark stays. The runner clears it when T92 lands.

## Tried
- ssh mba (the Mac in ~/.ssh/config) to run the Mac app. The hostname did not resolve ("Could not resolve hostname mbas-macbook-air"). So the Mac check stays for a person.

## Not verified
- The run page's Try these by hand card after the runner re-reads the file. It shows only once T92 lands and the triage mark is cleared.
- No by-hand check was run. None could run on this machine or the t490. They need a phone, a Mac, an NVIDIA GPU, the person's own desktop, or the person's eye.
