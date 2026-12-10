# R75: phone ground check after B78

result: partial: ground checked on the iPhone 15 Pro; the truck ramp was not shot

## What I did
- ssh to omarchy-desktop answers now. Took the phone lock, installed v0.29.0 (has B78) with `ui-15.sh install`.
- WDA had a stale runner (pid 546) on the phone; killed it with `ios kill --pid`, then it came up.
- Rode free09 (MX World's "freeride maps") with Graphics Auto: shots and log. Then pushed settings with `render_scale = 100`, rode again, shot the same spot. Put the original settings back, unlocked the phone.
- Findings, shots and logs are in research/b78/ (findings.md first). Short: the phone sat at saved scale 50 with the GPU at about 5 ms; at 100 the ladder settles at 0.75 and holds 60 fps.
- Filed B141: let Auto climb back from a saved stepped-down scale.

## Tried that failed
- First `launch` over ssh failed: WDA did not answer (stale runner on the phone, above).

## Not verified
- The semi truck's wooden ramp: not reached by touch. Ground near the machine was shot instead.
- The ramp's disc texture size (`--dump-textures`): not run.
- Where the saved `render_scale = 50` came from: not traced.

## Update 12-10
- Ran `--dump-textures` (old built game from the main checkout, output in scratch). Ramp-like textures are 128 to 256 px, under the 512 cap. See research/b78/findings.md, "Ramp texture size".
- Ramp still not shot on the phone; the file match is a guess.

**Not verified**: ramp shot on phone; which file is the ramp's texture; origin of the saved scale 50.
