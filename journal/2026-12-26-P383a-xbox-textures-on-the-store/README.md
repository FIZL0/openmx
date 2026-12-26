# P383a — every same-size Xbox texture, on the mod store

The Xbox textures pack is on the mod store as mxunleashed's, for testing.

The code and the pack were done on 2026-12-01; today the pack was checked, not packed again.

## What I did

- Earlier entries: `research/journal/2026-11-22-p383a-xbox-texture-picks/`.
- Checked the pack in `~/repos/openmx/mods/xbox-textures`: 9,374 PNGs, 8,998 the same size and 376 with more pixels. The 50 smaller Xbox pictures stay PS2.
- No file in `textures-src` is newer than the pack, so nothing was packed again.
- The worktree's own git-ignored `mods/xbox-textures` went with the old worktree and was not remade.
- Staged a store copy in `target/`: `textures/xbox_textures/` without `survey.tsv` (the store refuses `.tsv`), and a `mod.json` with id `xbox_textures`, version 1.0.0, source game "MX Unleashed (Xbox)".
- Ran the game's own `package` from a temporary, uncommitted test. It made `mod.zip`, `meta.json` and `preview.webp`. The zip is 292,338,457 bytes, sha256 `c4fa7148d1483eea9dc3b7b0356158aa9cfd47d6b923786ce3a0beb8ecfcb7ca`.
- Uploaded with Python `huggingface_hub` 2.8.0 and `hf_xet`: `create_commit` to `refs/pr/1` on dataset FIZL0/openmx-mods. Checked first that the account is mxunleashed and that PR #1 is open and is mxunleashed's.
- Commit: https://huggingface.co/datasets/FIZL0/openmx-mods/commit/1359459575b5cf13e7c7e1fb7bac4c313c95f693
- FIZL0's `hf-token.txt` was not used. `index.json` was not refreshed; the game re-reads a pull request whose head changed, so it is not needed.

## What failed

- `openmx --mod-store-admin upload` with id `xbox-textures`: "no mods of yours". An id takes only a-z, 0-9 and `_` (with an underscore inside). The uploader also looks only in `mods/textures/`. So the pack, as `xbox_textures.py pack` writes it, cannot be uploaded as it is.
- The same upload with id `xbox_textures` got Hugging Face 400: "Pull request LFS uploads without write access require the xet transfer adapter". Our uploader has no xet, so this would likely stop every player without write access. Filed as B181.

## Result

- A temporary uncommitted test used the game's store code against the live store. It listed 114 mods, including `xbox_textures` by mxunleashed on `refs/pr/1`. The preview loaded. The install finished in under 14 s. Then 2,408 textures were read from the pack. Keys repeat across archives, so that is fewer than 9,374.
- Headless rides of free06 and free09, pack on and off, one picture each at frame 59. Looked at side by side: no holes, no wrong colours. About half the pixels change slightly (mean difference 5.6 and 7.0 of 255).

## Not verified

- Only those two tracks, at their start, were looked at. Other tracks, menus and the Xbox button pictures (the pack brings the Xbox's own buttons) were not.
- Not installed on a phone or in the browser. The 292 MB zip's load time and memory there were not measured.
- A player with both the local `mods/xbox-textures` and the store's `xbox_textures` gets the same pictures twice. Not tried.

## Left behind

- The staging folder `target/p383a-up` (about 600 MB, git-ignored, no token in it): the safety check refused its removal. Safe to delete.
- The mod stays on PR #1 on purpose.
