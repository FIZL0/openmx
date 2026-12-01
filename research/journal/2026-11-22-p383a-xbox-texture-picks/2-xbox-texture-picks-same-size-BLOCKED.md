# 2 — xbox texture picks, same size (BLOCKED)

Task P383a. 2026-12-01.

## What I did

- The user answered the pick page: no picking. Keep ALL the same-size Xbox textures.
- `tools/xbox_textures.py`: new constant `KEEP_SAME_SIZE = True` next to `KEEP`. `pack` keeps an Xbox picture
  whose width and height equal the PS2 one's (survey.tsv reason "same size"). Smaller Xbox pictures stay PS2.
  `pack ... --no-same-size` (put before any `--keep`) gives the old behaviour.
  Chose a switch over writing ~2,142 stems into `KEEP`: same result, and it follows new dumps.
- `crates/openmx/tests/xbox_textures.rs`: the pack test runs with `--no-same-size` for the old steps and adds a
  default run at the end: the 8x8 rock is kept, survey says "same size".
- Unpacked the Xbox disc again (`tools/xbox_xiso.py`, then `tools/xbox_res.py` on each `.res`) into the
  git-ignored `target/p383a/R` of the worktree: 520 `.res`, 9,565 `.dxt`, as P383.
- Packed from `~/repos/openmx/mods/textures-src`: 9,424 pairs, 9,374 Xbox pictures kept (376 bigger + 8,998
  same size), 1,258 PS2 textures with no Xbox twin. Written to the worktree's `mods/xbox-textures` and the
  user's `~/repos/openmx/mods/xbox-textures`. `diff -rq` of the two: identical. 297 MB, 9,374 PNGs.

## What the original does

Not a simulation task: the Xbox disc is only a texture source; the PS2 game is unchanged with the pack off.

## How it was proved

- `cargo test -p openmx --test xbox_textures`: 6 passed.
- The shell reads the pack: `openmx --headless --frames 2 --mods <mods> --textures upscaled` prints
  `textures: 2408 from 1 texture packs` (was 274; keys repeat across archives).

## Not verified / not 1:1

- **Upload NOT done.** No mxunleashed Hugging Face token on this machine: `~/.config/openmx` has only FIZL0's
  `hf-token.txt`, and there is no `~/.claude/ACCESS.md`. FIZL0's token was not used.
- **In a ride**: the same-size pictures were not looked at in a ride (only the load line was checked).
- **Alpha caveats**: the 0x37/alpha caveats from entry 1 still apply, to more pictures now.
- **Size on the store**: whether 297 MB is fine for the store was not checked.

## Next

- Get an mxunleashed write token from the person.
- Write a token file: line 1 `mxunleashed`, line 2 the token (`modstore_up.rs` admin reads `name` then `token`).
- Run `openmx --mod-store-admin --token FILE upload ~/repos/openmx/mods xbox-textures`.
- Delete the token file.
