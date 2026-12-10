# F116: semi ramp matched to its texture file

result: fixed

## What was done

- The semi truck is four path toys in `free09.toy`: `free_trailercab`, `free_trailerA`, `free_trailerC`, `free_trailerD`.
- The only wooden plank picture on the semi is `woodsiding2` (128 x 128). It is on trailers A and C.
- Compared by eye with the user's `IMG_2759` crop: same grey boards, dark seams, light patch.
- So the ramp is `woodsiding2`. The cap (512 px) does not touch a 128 px picture.
- Added the example `crates/game-render/examples/model_textures.rs`. Run it with `cargo run --release -p game-render --example model_textures -- free09`.
- Saved its semi lines in `research/b78/f116-semi-materials.txt`.
- Appended the result to `research/b78/findings.md`. It replaces the earlier guess.

## What failed or was tried

- An earlier session's dump (`--dump-textures`) gave only a name guess. The ramp was not tied to one file.
- No existing command tied a toy model to its textures. So the example was added.

## Not verified

- No phone shot of the ramp. The person asked (12-05) that the iPhone 15 Pro be used only when nothing else can show it. The texture match does not depend on the device.
- Which of trailer A or C the user stood on. Both use the same picture, so the answer does not change.
- No desktop shot of the moving trailer. No camera pose for a path toy at a given time was looked up. The match by eye was taken as enough.
