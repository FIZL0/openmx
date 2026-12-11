# R95: the big screen above the SX04 stands

Result: found. The original puts a live picture on it (drawn into a texture while the game runs). The port has no such picture, so it draws the screen's material with no texture, and that comes out white.

## What the original shows
- A small picture of the track: a dirt hill under sky, seen from a distance (`centre-s-pair-top.jpg`, original left, openmx right). It is a camera view, not a movie file.
- Next to it are two THQ logo panels. Those are ordinary textures and the port draws them.

## The screen in the SX04 import (`openmx-mods/mods/tracks/mxvatv_sx04`)
- Props: `Geo/alt-01_stadium01.psg`, `alt-01_stadium07.psg`, `alt-01_stadium08.psg`. Each has a mesh whose material is `screen`.
- Material: `Tex/Screen.psm`. One pass, `Vu1StripPrelitScaled`, `TextureMap_1 = RenderTarget`, `ShaderRGBA = 128,128,128,0`, `dependentMaterial_1 = tex\JumboTronSetup`.
- Texture: none on disk. `RenderTarget` is not a `.pst`. The importer says so in `mod.json`: "screen.psm wants RenderTarget.pst, on no part of the PSR".
- `tex/JumboTronSetup.psm` is the recipe for that texture: a 256x128 render target (`renderTargetWidth = 256`, `renderTargetHeight = 128`, `clearTargetBeforeUse = 0`), with a filter stream that copies it to the frame buffer and one that restores the frame buffer. `SX04.toy` names it under `; STADIUM JUMBOTRON` (`Tex\JumboTronSetup`, `Tex\Screen`).
- `Tex/Jumbo_A.psm` (`Jumbo_A.pst`) is a separate material for the sign's frame art. It is not the picture.
- Same on the other 31 stadium maps: `notes/mxvatv.md` lists `screen.psm` wanting `RenderTarget` as one of the three kinds of missing texture, and V25's journal (`research/journal/2026-10-20-v25-textures-and-lighting`) already named it "the stadium screen... the game draws a live camera into it".

## Why the port draws white
- The texture loader looks for `RenderTarget` as a file, finds none, and the material is drawn untextured.
- Untextured here means the lit colour of `ShaderRGBA 128,128,128` over no texel. The shot shows it as flat white, the same on the GPU and the software renderer (T51's `sx04-centre-s-original-gpu-software.jpg`).
- Nothing in `crates/game-render` creates a render target for a material. The only render-to-texture code is the ground's screen-space splat (`splat.rs`, V67), which is a different thing.

## Shot
- `centre-s.openmx.png`: GPU, pose `448,114.99921,448,0,-8,85`, the same pose and flags as T51's `shoot.sh` (run with `--renderer gpu`, using another slot's release build of the same main, since this slot has none).
- `centre-s-pair-top.jpg`: top 200 px of the original (left, from the accuracy harness) beside openmx (right).

## What I could not tell
- Which camera the original draws into the screen (a fixed view of the track, or the rider's view). In the one original shot it looks like a distant view of the dirt, not the screen of the camera we shoot from. Finding out needs a second original shot from another pose, or a read of the game's code that fills the target.

## Follow-up
- F120: find the camera and draw the picture on the stadium screens.

## Not verified
- The camera that feeds the screen (above): one original shot only.
- The software renderer was not re-shot; T51's picture of it is the evidence it is white too.
