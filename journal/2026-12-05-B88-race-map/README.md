# B88: a race draws the original's race map, not free ride's radar

A player saw free ride's turning radar in a race. The original shows a race map there instead: the
track's outline, which never turns, with a dot for every rider. The port now draws that race map
in races. Free ride keeps its radar.

reproduced: yes. On main's code, a headless race on Hillsboro (nat11) draws the radar, with no AI
riders on it (`port-before.png`).

## What the original does

Read in the PS2 boot program (SLUS-20767): `./kit fn 2a94c0` (setup), `2ab080` (the box), `2aad40`
(humans), `2aa320` (AI riders) and `2a9c20` (icons). The PC decomp's `MXOverlayRacingMap` does the
same math.

- **Art.** `sglracui.res`, the single race's UI archive, holds it all:
  - `ui\tex\<track>_map`: the outline, 128x128;
  - `map_icon_player`: an arrow, 16x16;
  - `map_icon_ai`: a dot, 8x8.
- **The world box.** `ui\radarcoords.txt`, section `[<track>_map]`, gives `radarLeft`, `radarTop`,
  `radarRight` and `radarBottom` in feet. The scale is `(right − left) / 128` feet a pixel; nat11 is
  2304..3456, so 9 ft a pixel. There are 55 sections; all 46 race tracks have one.
- **Place.** `racingmap.lyt` puts the Race Map at 30,290, 128x128, from its top-left.
- **A rider's spot.** Across: `30 + (x − left) / scale`. Down: `290 + (top − z) / scale`. Each is held
  to the picture and cut to a whole pixel. So north is up and east is right.
- **Icons.**
  - Humans are arrows, turned by `acos(f.z)` of their flat forward, or `2π` less that when
    `f.x < 0`.
  - The first human is red (0xffff0000) and the others blue (0xff0000ff).
  - AI riders are green dots (0xff00ff00).

## What I did

- `crates/openmx/src/race_map.rs` (new):
  - `Bounds::of` reads radarcoords.txt;
  - `Bounds::place` and `turn` hold the math above;
  - `RaceMap::load` gets the box and the three pictures off the disc;
  - `quads` lays out the picture, then the AI dots, then the humans' arrows, with player 1 drawn
    last so it is on top.
- `ride_hud.rs`:
  - `Shown` gets `race_map`. When it is set, the corner draws the race map in the radar's place,
    from the bottom-left like the radar, moved right of the touch stick the same way.
  - The Minimap setting hides it as it hides the radar.
  - The map's pictures come after the HUD's two atlases, in the GPU list and on the software path.
  - `Drawn` records the map's box and each dot.
- `main.rs` (`RideHud`): the humans are every view's camera target in seat order. The AI riders come
  from `ride.rs`: the first seat's session's players 1 and on, those an AI rides.
- `main/ride.rs`: a race loads its track's race map, and adds its pictures to the GPU's list (the
  front end's base moves past them). A track with none (a mod's) prints `race: no race map for …`
  and keeps the radar.
- `tests/race_map.rs` (new, 7 tests), and the race_map mount in the 4 tests that mount
  `ride_hud.rs`.
- GLOSSARY: "race map" and "radar".

## How it was checked

- **The original.** In PCSX2 copy 3, I loaded the reported state (the Nationals menu on Hillsboro),
  set Race Mode to Single Race and started it. In the race HUD (`raw-o7.png`), the grey outline sits in
  the bottom-left, with the red arrow at the start and green AI dots.
- **Side by side** (`corner-pair.png`, both at 640x448, the corners at 2x): the outline's place and
  size match the original's to a pixel or two. The red arrow sits at the same spot, pointing up the
  start straight. The AI dots are elsewhere because the two shots are at different moments of the
  race.
- **Free ride unchanged.** free06, frame 80, main's binary against this branch's:
  - 24 pixels of 286,720 differ, all on the rider in the middle;
  - main against itself differs by 147, so that is run-to-run noise;
  - the radar corner differs by 2.5 pixels, also noise.
- **Two players** on sx01: each view draws its own race map (`port-2p.png`).
- **Tests.** `cargo test -p openmx --test race_map`: 7 pass. The disc test ran (checked with
  `--nocapture`; no skip). The 4 tests that mount `ride_hud.rs` pass too (ride_hud, freestyle_event,
  trick_hud, switch_trick).
  - `a_race_draws_its_map_in_place_of_the_radar` is the bug's check. With a map: no radar, the map
    at the layout's place and scale, each icon in its colour on the software path. Without one: the
    radar as before.
- `shots.sh` here has the shot commands. The shots are game data and are not in the repo.

## Not verified

- **Blue for the other humans** is read from the code only. The capture is one player, so it shows
  only red and green.
- **Icon centring**: the icons are centred on their spot. The code sets what looks like a centre
  justification, and the red arrow lines up in the shots, but I did not prove it.
- **Arrow turning clockwise**: checked only for a rider facing north at the start. No turned arrow
  was captured.
- **Split screen** uses the full-screen place from the view's corner, scaled with the view, as the
  radar does. The original's `racingmaphorizontal.lyt` and `racingmapvertical.lyt` are not used. Every
  view shows player 1 in red; whether the original colours per view was not read.
- **Not drawn**: `map_icon_check`, `map_icon_hit` and `map_icon_nc_x`, which are in the archive but
  not used by the race setup I read. Also free11's fixed `nat11_map`, for event type 5, which is
  freestyle.
- **Other builds**: the web (wasm32) build was not compiled; the target is not installed here.
  Android and iOS were not built either.

Next: capture a two-player race in the original to see whether player 2's arrow is blue in both views,
and a turned arrow to confirm the rotation.
