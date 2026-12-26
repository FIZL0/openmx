# s1 glossary

The words for each thing in s1: what the person says, what the app shows and what the code calls it, with
a plain definition and the words to avoid. Kept by `agent-runner glossary` (add, show, forget); no implementation
detail. (Format after mattpocock/skills domain-modeling, MIT.)

## Language

**Auto Photos**:
Photo mode pictures taken on their own at a wreck, a landed trick or the race results screen, saved in the photos folder
_On screen_: Auto Photos (Settings, Display)
_In code_: photo::Auto, menu::AutoPhotos, --auto-photos

**odometer**:
Feet a race card's bike has ridden forward since the grid placed it, counted by its statistics tracker; the results' stats commit counts it as feet ridden
_In code_: race::Tracker::odometer

**race clock**:
The score manager's clock: seconds since the tick after the race's drop, standing once the tip's popup is up; the stats commit reads it as time played and raced
_In code_: race::Race::clock

**outro scene**:
The short tune that plays when a race ends, picked by the best place a player took; the tip popup comes up 2.05 s before it ends, or 7 s on when it has nothing to play
_In code_: race::Supercross::outros, race::Race::stage, race_start::outro_lengths
_Avoid_: race-end ditty

**Safe spot**:
The last place a driven car stood on level, clear ground: where a pause-menu Restart puts that car back, instead of its bay.
_In code_: car::Store::record, InPlay::record
_Avoid_: checkpoint, respawn point

**MXA track**:
A track file saved by MXA Track Studio (.mxatrack); dropped in mods/tracks it is made a track mod named mxa_<id> and rides as a freeride, with its ground texture, props and stadium
_Said_: .mxatrack
_In code_: stitch::mxa, track_mods::import_mxa

**Props Put Back**:
The port's own switch, off by default: every knocked prop goes back to its spot when a human rider poofs or goes through the lap line; the original leaves them where they lie
_Said_: the movable props need to reset when the player poofs or goes past the start
_On screen_: --props-put-back
_In code_: prop_set::PropSet::put_back_with_rider, prop_set::PropSet::put_back_all
_Avoid_: prop reset

**Drawn riding ragdoll**:
An online seat's riding ragdoll that the shell steps for the picture only, beside the online ride, so the rider on the bike is drawn as springy as offline; the ride itself never sees it.
_Said_: draw-only shadow
_In code_: net::riding::DrawnRiding
_Avoid_: shadow

**race map**:
The track's outline in a race's bottom-left corner, never turning, with a dot for every rider: humans' arrows (player 1 red, others blue) and the AI riders' green dots; it takes the radar's place in a race
_Said_: race minimap
_In code_: race_map::RaceMap, ride_hud::Shown::race_map
_Avoid_: race radar

**radar**:
Free ride's round map in the bottom-left corner that turns with the rider, the rider's arrow in its middle and other riders and activities marked round it
_Said_: minimap
_On screen_: Minimap (Settings)
_In code_: overlay::radar_mark, ride_hud radar

**Haptic tick**:
The phone's short buzz when an on-screen control is pressed, or a smaller one when the touch stick reaches its edge
_Said_: haptic tick
_On screen_: Vibration
_In code_: touch_pad::Tick, take_tick, haptic
_Avoid_: buzz, vibrate, rumble

**16-Bit Colour**:
The original's own screen picture: 5 bits a colour with the PS2's fine dither pattern, a little darker, grainy and banded
_Said_: 16-bit frame
_On screen_: 16-Bit Colour
_In code_: Settings::colour16, Renderer::frame16, --colour16
_Avoid_: PSMCT16S mode

**flash group**:
One of the numbered sets of crowd camera flashes in an MX vs. ATV stadium (CameraFlash01, 02, 03); each set pops its own few flashes at a time and bursts at a finish or a trick.
_In code_: camera_flashes::FlashGroups

**Big screen**:
The video board above a stadium's stands in MX vs. ATV and Untamed, showing the player's own view
_Said_: the big screen above the stands
_In code_: big_screen, BigScreens
_Avoid_: jumbotron, video wall
