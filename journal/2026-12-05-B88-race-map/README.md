# B88: a race draws the original's race map, not free ride's radar

A player saw free ride's turning radar in a race. The original shows a race map in that spot instead.
It is the track's outline, which does not turn, with a dot for each rider.

- The port now draws the race map in races.
- Free ride keeps its radar.

reproduced: yes. On main's code, a headless race on Hillsboro (nat11) draws the radar, with no AI
riders on it (`port-before.png`).

## What the original does

I read this in the PS2 boot program (SLUS-20767), at these addresses:

- `./kit fn 2a94c0`: setup
- `2ab080`: the box
- `2aad40`: humans
- `2aa320`: AI riders
- `2a9c20`: icons

The PC decomp's `MXOverlayRacingMap` does the same math.

- **Art.** `sglracui.res`, the single race's UI archive, holds all of it:
  - `ui\tex\<track>_map`: the outline, 128x128.
  - `map_icon_player`: an arrow, 16x16.
  - `map_icon_ai`: a dot, 8x8.
- **The world box.** `ui\radarcoords.txt`, section `[<track>_map]`, gives `radarLeft`, `radarTop`,
  `radarRight` and `radarBottom` in feet.
  - The scale is `(right − left) / 128` feet a pixel.
  - nat11 runs 2304..3456, so 9 ft a pixel.
  - There are 55 sections. All 46 race tracks have one.
- **Place.** `racingmap.lyt` puts the race map at 30,290, 128x128, counted from its top-left.
- **A rider's spot.**
  - Across: `30 + (x − left) / scale`.
  - Down: `290 + (top − z) / scale`.
  - Each value is held to the picture and cut to a whole pixel.
  - North is up. East is right.
- **Icons.**
  - Humans are arrows. Each turns by `acos(f.z)` of its flat forward, or `2π` less that when
    `f.x < 0`.
  - The first human is red (0xffff0000). The others are blue (0xff0000ff).
  - AI riders are green dots (0xff00ff00).

## What I did

- `crates/openmx/src/race_map.rs` (new):
  - `Bounds::of` reads radarcoords.txt.
  - `Bounds::place` and `turn` hold the math above.
  - `RaceMap::load` gets the box and the three pictures off the disc.
  - `quads` lays out the picture, then the AI dots, then the humans' arrows.
  - Player 1 is drawn last, so it is on top.
- `ride_hud.rs`:
  - `Shown` gets `race_map`. When it is set, the corner draws the race map in the radar's place.
  - It sits bottom-left, like the radar. It moves right of the touch stick, the same way.
  - The Minimap setting hides it, as it hides the radar.
  - The map's pictures come after the HUD's two atlases, in the GPU list and on the software path.
  - `Drawn` records the map's box and each dot.
- `main.rs` (`RideHud`): the humans are every view's camera target, in seat order.
  - The AI riders come from `ride.rs`: the first seat's session's players 1 and on, those an AI rides.
- `main/ride.rs`: a race loads its track's race map and adds its pictures to the GPU's list.
  - The front end's base moves past them.
  - A track with no race map (a mod's) prints `race: no race map for …` and keeps the radar.
- `tests/race_map.rs` (new, 7 tests), and the race_map mount in the 4 tests that mount `ride_hud.rs`.
- GLOSSARY: "race map" and "radar".

## How it was checked

- **The original.** In PCSX2 copy 3, I loaded the reported state (the Nationals menu on Hillsboro).
  I set Race Mode to Single Race and started it.
  - In the race HUD (`raw-o7.png`), the grey outline sits bottom-left.
  - The red arrow is at the start. Green AI dots are on the track.
- **Side by side** (`corner-pair.png`, both at 640x448, corners at 2x):
  - The outline's place and size match the original's to a pixel or two.
  - The red arrow sits at the same spot, pointing up the start straight.
  - The AI dots are elsewhere, because the two shots are at different moments of the race.
- **Free ride unchanged.** free06, frame 80, main's binary against this branch's:
  - 24 pixels of 286,720 differ, all on the rider in the middle.
  - Main against itself differs by 147. That is run-to-run noise.
  - The radar corner differs by 2.5 pixels. Also noise.
- **Two players** on sx01: each view draws its own race map (`port-2p.png`).
- **Tests.** `cargo test -p openmx --test race_map`: 7 pass.
  - The disc test ran. I checked with `--nocapture`; it did not skip.
  - The 4 tests that mount `ride_hud.rs` pass too: ride_hud, freestyle_event, trick_hud, switch_trick.
  - `a_race_draws_its_map_in_place_of_the_radar` is the bug's check.
    - With a map: no radar. The map is at the layout's place and scale, and each icon is in its
      colour on the software path.
    - Without one: the radar, as before.
- `shots.sh` here has the shot commands. The shots are game data and are not in the repo.

## Not verified

- **Blue for the other humans** is read from the code only. The capture has one player, so it shows
  only red and green.
- **Icon centring.** The icons are centred on their spot. The code seems to set centre
  justification, and the red arrow lines up in the shots. I did not prove it.
- **Arrow turning clockwise.** Checked only for a rider facing north at the start. No turned arrow
  was captured.
- **Split screen** uses the full-screen place from the view's corner, scaled with the view, as the
  radar does.
  - The original's `racingmaphorizontal.lyt` and `racingmapvertical.lyt` are not used.
  - Every view shows player 1 in red. I did not read whether the original colours per view.
- **Not drawn:**
  - `map_icon_check`, `map_icon_hit` and `map_icon_nc_x`. They are in the archive, but the race
    setup I read does not use them.
  - free11's fixed `nat11_map`, for event type 5, which is freestyle.
- **Other builds.** The web (wasm32) build was not compiled; the target is not installed here.
  Android and iOS were not built either.
- **Online races.** Humans come from this machine's views and AI riders from the first seat's
  session. Whether online opponents show on the map was not tried.
- **A race started from the menu** was not shot. Only headless `--race` was. Both set the same race
  setup, so the map loads the same way.
- **Spot limits.** Spots are held to 30..158, as read. The picture's last pixel is 157, so an icon can
  sit one pixel past it. The original does the same as far as I read.

Next: capture a two-player race in the original to see whether player 2's arrow is blue in both
views, and a turned arrow to confirm the rotation.
