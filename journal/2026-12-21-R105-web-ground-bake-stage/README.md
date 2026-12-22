# R105: the web ground bake stage

Findings are in `research/web-ground-brightness/README.md`. Short: the bake is the same on both builds. The desktop shell swaps in its texture pack by default, and the web cannot load one. Result: explained; no bake fix is needed, and whether the web gets texture packs is F124. No product change. Only the OPFS mod files' hashes were not taken (they are served byte for byte from the desktop's folder); free09 was not re-measured.

## What I did

- Read the bake code in `worlds.rs` (`map_paint`) and `world_dress.rs` (`bake_splat_sharp`).
- Wrote `bake-hash-probe.patch` (not applied). It hashes each stage per tile and logs the lighting values.
- Desktop build: about 1 min. Web build: about 20 min. One run each, same free07 pose.
- Diffed the sorted logs. The inputs matched on every tile; the bake outputs differed.
- Found the texture pack line in the desktop log.
- Control: desktop with `--textures original`. Its bake log matched the web's (diff: 0 lines), and its patch means matched too.

## What failed

- R104's comparison by layer index was misleading. Layers arrive in a different order on the web, and the two builds hold different textures. Comparing index by index mixed up pack and disc layers.

## Not verified

- Other browsers or GPUs: chromium with ANGLE on Vulkan (AMD) only.
- free09 was not re-measured.
- Why the pack is darker than the disc was not examined.
- The web with a pack was not tried, since the web cannot load one.
- Follow-up F124 (later): decide whether the web reads texture packs.
