# 1 — mxatrack scenery (READY)

An MXA track now comes with its ground texture, its props and its stadium. Props stand with their looks, and their solid parts stop the bike. A stadium track gets the stands, crowd and lights of the venue the document names.

Task MD260. 2026-12-26.

## What I did

- `crates/stitch/src/mxascenery.rs`: lays out what stands on an MXA track besides its ground.
  - Ground texture: the one the document names, drawn at its `textureScale`.
  - Props: each with its look. Its solid pieces of `collision.msc` become `.col` meshes, so the bike hits them.
  - Stadium: the venue the document names, with its stands, crowd, camera flashes, light, fog and sky.
  - Followed from the document: `textureScale`, `venueScale`, `venueOffset`, `venueTrackside`, `hiddenVenueEntries` and `originalVenueLighting`.
  - Looks come from installed `mxvatv_*` track mods (models, stadiums, `SXnn_d` ground). They also come from an MX vs. ATV Unleashed PC folder (`media/` ground textures). That folder is found through `OPENMX_MXVATV_PC` or Steam's libraries.
  - Not found on the machine: MXA's own plain boxes and stands, the collision shape in grey, and a generated dirt texture. Each is named in the mod's `missing` list.
  - The stadium walls: a stadium track has no map edge. A bike that rode off the 720 ft ground fell for ever (y -1626 after 675 ticks). Four unseen walls now stand one sample inside the ground's end. The ride crashes at the edge and respawns.
- `crates/stitch/src/mxafiles.rs`: writes the game files (`.col`, `.psg`, `.pst`, `.psm`). Reads the `.tga` and `.png` pictures.
- `crates/openmx/src/track_mods.rs`: a track mod is made again in two cases.
  - The layout version is newer (LAYOUT 2).
  - Something was missing, and an `mxvatv` mod or game folder has come or gone.
- Glossary: "MXA track" now also says it comes with its ground texture, props and stadium.

## What the original does

- MXA Track Studio's rules for props and stadiums are MXA's own. Which model a prop kind is, how one is placed, where a stadium's middle is, and which of its models are trackside. They are read in TrackCore's `TrackWorld`, `CustomModels` and `GameAssets`.

## How it was proved

- `crates/stitch/tests/mxa_scenery.rs` (7 tests). They use a small made-up stadium mod and game folder.
- `crates/openmx/tests/mxa_track.rs` (3 rides):
  - A plain track.
  - A solid prop stops the bike, and the ground has a detail map.
  - The stadium edge holds the bike.
- `track_mods.rs` unit test: a track is made again when it should be.
- Headless shots of a made package in the real SX01 stadium mod, with the PC `dirt_01.tga` as the ground:
  - 3034 props in the scene (6 of the track's, the rest the stadium's).
  - 6 of 6 collision meshes are solid.
  - 697 camera flashes.
  - Ground is brown dirt. The stands, sky, bale, cone, fence and palm are in place.

- Two files written by MXA's own exporter. TrackCore's sources were built with a stand-in for Unity's vectors, meshes, JSON and noise, and its `TrackFiles.Export` wrote its two sample tracks; its own `Open` read them back. openMX then made and rode both, 200 ticks:
  - "Foundry Stadium SX" (1280 ft, 32-digit id, SX01, `dirt_20.tga`), with a solid imported crate, a bale, a cone, a fence and a tree added: 2883 props in the scene, 5 of 5 collision meshes, a detail map. The crate stops the bike at its near face. The cone and the fence are named as missing with only SX01 installed.
  - "Red Mesa National" (4096 x 3584 ft, Outdoor, `dirt_01.tga`): rides and jumps. Its paint layers were cleared first: with the stand-in noise MXA refused their masks.

## Seen in the shots

- Between the end of the ground and the stadium's wall there is a bare gap in the fog's colour.
- SX01's own bales and banners stand where they stand on SX01's track, as MXA has them. The document can hide them.

## Not verified / not 1:1

- **No `.mxatrack` saved by the Track Studio program itself.** None exists on this machine, and Track Studio is not installed. The two files above come from MXA's exporter code, not from its editor.
- **Prop solidity.** Not checked whether MXA's props are solid from both sides. openMX's meshes are solid from the outside only, by the order of their corners.
- **Looks side by side.** Not compared with MXA itself.
- **JPEG pictures.** A JPEG picture on an imported model is not read. It is drawn in its flat colour.
- **Left out (outside the task).** Painted ground layers (`surfaceLayers`). An Outdoor track's own sky and lighting.

## Next

The person: make a track with a stadium and props in MXA Track Studio. Save the `.mxatrack` into `mods/tracks/`, then ride `mxa_<id>`. Compare the look with MXA itself. Check whether the props are solid from both sides.
