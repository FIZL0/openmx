# T89: triage the Try these by hand list

- The list (runner state, `.runner/outcome/by-hand.json` in the main checkout, git-ignored) had 12 checks, over `[run] by_hand_max` 10.
- Dropped V168's "Run the Mac app on a Mac, and install the iPhone and Android apps from the latest release on a device". It duplicates V169's two checks (Mac app; iPhone and Android apps), which are newer.
- Ran C50's "shell ride on free09 leaves git status clean" here: `./kit display ./target/release/openmx --track free09 --headless --frames 60`. The binary was built 12-21 21:37, after C50 merged.
  - The ride wrote `progress/free09/1P.progress`.
  - `git status --short` stayed empty. `git status --ignored` listed `progress/` as ignored.
  - It passed, so I dropped it.
  - I removed the file the ride made afterwards.
- Kept 10:
  - F115, R75, F114, B141 (phone), B146 (NVIDIA GPU or Android phone), T47 (the person's own unlocked desktop), B149a and F119a (judging the original game against the port by eye), V169 x2 (Mac, phones).
  - None can be run with a shared tool here. The only one is the t490 laptop (Intel iGPU), which matches none of them.
- No per-check drop command exists in agent-runner, so the JSON was edited by hand with the file edit tool.
- The triage field (`"triage": "T89"`) was left for the runner to clear when T89 lands.

**Not verified**

- None. The count (10) was read back from the file.
