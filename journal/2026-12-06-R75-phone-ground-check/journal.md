# R75: phone ground check after B78

result: check skipped: iPhone 15 Pro rides (omarchy-desktop unreachable)

## What I did
- B78 is merged (1c6db0e14: F97's pages-alone ground was the blur). Release 0.25.0 is the latest tag on main.
- `ssh omarchy-desktop` timed out on port 22 (08:xx 12-06, same as 12-05). The iPhone rig hangs off that machine, so no ride, no shots, no log.

## Not verified
- Sharpness of the ground and the truck's wooden ramp on the iPhone 15 Pro (MX World, free09, Graphics Auto): no phone access.
- GPU ms a frame and render scale in the phone log: same reason.
- Ramp texture size from `--dump-textures`: not run; it matters only if the ramp is still blurry, which needs the phone shots first.

## Next
- When omarchy-desktop answers ssh: install the release that holds B78 (0.25.0 or later) with `ui-15.sh <ID> install`, ride both worlds, shoot with `ui-15.sh shot`, pull `openmx-log.txt`, put shots in research/b78/ beside the user's three.
- If the ramp is still soft: `--dump-textures` for its disc size, then compare with the 512 px cap (P223) and the render scale lines (P399).
