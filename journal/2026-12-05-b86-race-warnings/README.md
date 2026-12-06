# B86: races now warn "Wrong Way!" and "Off Track"

Races did not warn a player who left the track or rode the wrong way. The sim already set the
flags. The shell never drew them. Now the shell draws them, in orange, under the lap readout.

The bug

- Player report on 12-05: races don't warn a player who leaves the track or rides the wrong way.
  Video: https://streamable.com/u21nke
- The player's PCSX2 state is `.runner/uploads/20261205-145225-mxu.p2m2_SaveState.p2s`. It sits at
  MX Unleashed's Nationals track select on Hillsboro. `player-state.png` in this folder is its
  own screenshot.
- The brief named SLUS-21104. That is MX vs. ATV. The state and this repo's game are MX Unleashed
  (SLUS-20767), so that is the game I looked at.
- Cause: game-sim already ports the original's per-card warnings (S302).
  `RaceRules::off_warning` and `wrong_way` set the card flags OFF_WARNING (0x1000) and
  WRONG_WAY (0x2000) in a live race.
- Nothing in the openmx shell read those flags. `git grep OFF_WARNING\|WRONG_WAY main -- crates/openmx`
  finds nothing.
- Reproduced: yes. game-sim is unchanged by this task. The headless ride below shows its flags go
  up on main's sim. Main's shell has no code that reads them. The new test needs
  `race: player 1 warned:` lines that main's shell never prints, so it fails on main.

What the original does (decomp `context/decomp/boot.c` and the ELF)

- OffWarning slot (0x27f240): while the card has 0x1000, it shows "Off Track" in the
  OffTrackWarning text box and turns on an arrow back to the track. Otherwise it hides the text,
  the arrow and the countdown.
- WrongWay slot (0x27f430): while the card has 0x2000 but not 0x1000, it shows "Wrong Way!" in the
  same box. With neither flag, it hides the box.
- OffNag slot (0x2814d0): while off the track (not in practice), it counts down 5 to 1 from the
  off-track clock in the OffTrackCountdown box.
- OffTooLong slot (0x27f5a0): it resets the bike to the track, unless the card has flag 0x10.
- Layout from `sglracui.res` (`ui\racingoverlays.lyt` and `racingoverlays1.lyr`):
  - OffTrackWarning at x 320, y 83. Centred, top-justified, font yearlingdashboldoblique_18s,
    orange 255,153,0.
  - OffTrackCountdown at x 320, y 98. Font yearlingdashboldoblique_32, grey 200,200,200.
- Seen live in a kit copy (copy 3). Booted with `-statefile` on the player's state, then Single
  Race on Hillsboro.
  - `original-off-track.png`: orange arrow, orange "Off Track", grey "4".
  - `original-off-track-2.png`: a second off-track shot, countdown at "2".
  - `original-reset.png`: rider put back on the track after the countdown.
  - `original-race-start.png`: the race before riding.

The fix

- `crates/openmx/src/ride_hud.rs`: new `RaceWarning` (OffTrack, WrongWay). It is read from the
  player's card flags each frame. Off Track wins over Wrong Way. It is None once the card is out
  of the race or out of time.
- `RaceShown` has a new `warning` field. The HUD draws it as one orange, outlined line at the
  original's place (layout 320, 83, size 18). It is centred under the lap and place readout.
- `crates/openmx/src/main.rs` feeds the warning from the view's card.
- `crates/openmx/src/main/ride.rs` prints a line whenever a player's warning changes:
  - `race: player N warned: Wrong Way! at T s`
  - `race: player N warned: Off Track ...`
  - `race: player N warning gone ...`
  The headless test reads these lines.
- Tests:
  - `ride_hud.rs`: `the_race_warning_says_off_track_or_wrong_way_in_orange_under_the_lap`. It checks
    the flags map, and that the line is drawn orange and centred under the lap.
  - New `tests/race_warning.rs`: `a_backwards_race_ride_says_wrong_way_and_a_forward_one_does_not`.
    A headless sx01 race runs on a hand-written pad tape: wait 150 ticks, then gas with the full
    left stick for 75 ticks, then straight. It must print "warned: Wrong Way!". The same tape with
    no turn must not. It skips with no disc.

Checked

- `cargo test -p openmx --test ride_hud --test race_warning --test race_map`: all pass.
  ride_hud 100, race_warning 1.
- Backwards ride: "warned: Wrong Way! at 4.17s", then "warned: Off Track at 4.93s".
- Forward ride: no wrong-way line. Only "Off Track at 6.57s", because going straight on the gas
  leaves the track at the first turn.
- After shots from openmx (headless, 1280x720, `--shot-frame 230` and `270` on the backwards tape):
  `after-wrong-way.png` and `after-off-track.png`.

Differences from the original

- The HUD reads the flags every frame. The original shows and hides on each notice.
  - One edge differs. The original can hide the text when the off-track warning ends while
    wrong-way is still flagged, until the next notice. Ours shows "Wrong Way!" straight away.
- The original centres the text on its 640-wide screen. Ours sits under our lap readout. The HUD
  lays that out from the left on wide screens, so at 16:9 it is a bit left of the screen's middle.
  That matches the lap readout above it.
- Not ported: the countdown, the arrow, and the reset back to the track. They are filed as P403.
  The reset is a sim change. A countdown that resets nothing would mislead.

What failed

- `kit shot` often left half-written PNGs (sizes in whole 4096s). PCSX2's own snaps folder had
  the full files, so I copied from there.
- I could not catch the original's "Wrong Way!" on screen. Every U-turn on Hillsboro's narrow track
  hit the fence or left the track first, so it showed "Off Track" instead.

**Not verified**

- The original's "Wrong Way!" on screen. Its words and its place come from the code, not from a
  shot.
- main's binary was not run. The "before" rests on main's shell having no reader of the flags.
- How the warning looks on a phone or in split screen.

Next: P403 (countdown, arrow, reset back to the track).
