# 1 — machine packs on the store (FINAL)

Task F88. 2026-12-01.

## What I did

- Before: the store (FIZL0/openmx-mods, index.json) held 108 mods: 100 tracks, 4 worlds, 2 music, 2 trick
  packs, and no machines.
- Built five packs with openmx-mods `import-atv` at origin/main ab5db62. The local
  `~/repos/openmx-mods` build was stale and lacked untamed-cars and untamed-atv. Built in a scratch
  openmx-mods worktree with its own target dir.
  - MX vs. ATV: `mxvatv_atv` (14 MB), `mxvatv_cars` (12 MB), `mxvatv_fliers` (4.3 MB).
  - Untamed: `untamed_cars` (3.9 MB), `untamed_atv` (2.0 MB).
  - The two Untamed packs have no Cam/ folder (known gap, openmx-mods MD258). Uploaded as built.
- Uploaded as the mxunleashed account with `openmx --mod-store-admin upload`. Used a scratch two-line token
  file, deleted after. FIZL0's token was not used for the upload.
  - All five went onto mxunleashed's open PR #1 on the dataset.
- Refreshed the listing with `openmx --mod-store-admin index`: index.json now 113 mods.
  Commit: https://huggingface.co/datasets/FIZL0/openmx-mods/commit/670f15f75c221ccd8abebf2c88ebabe36ff3ec19
- Check: a temporary, uncommitted ignored test used the game's own store code. All five show on the
  Machines tab (author mxunleashed, refs/pr/1) and all five install.

## Not verified

- The packs are unverified on the store until a maintainer merges PR #1.
