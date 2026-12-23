# B167: races drop to about 2 fps on a slow PC

## What was wrong

- A player on Windows, v0.33.0, through RecompLauncher, reported races falling to 2 fps.
  Their PC, GPU, track and settings are unknown.
- Two causes, both reproduced here:
  - a. A race tick on a national costs far more than a free ride's tick. Each AI rider's
    searches read every plant and trunk of the track, on every search. nat01 has 20422 plants,
    15200 trunks and 703 meshes.
  - b. When a tick costs more than its 33 ms, the loop ran every owed tick before each picture.
    Catch-up allowed up to 500 ms (CATCH_UP). So the picture came about twice a second.

## Reproduced before the fix

Baseline on the unchanged code: `--timings --steady-clock`, OPENMX_THREADS=1, sim ms a tick.

- sx01 free ride: 1.11
- sx01 race: 5.33
- nat01 free ride: 3.97
- nat01 four-rider race: 36.57 (worst 104.88)
- nat01 with 1, 2 and 4 riders: 15.27, 33.08, 58.81 (machine loaded)

Wall clock, nat01, 4 riders, `--race-bot`, 15 s. The whole process was held to a share of one
core with `systemd-run --user --scope -p CPUQuota=N%`. Fps second by second.

| CPU share | Before (unchanged code) | After (final build) |
| --- | --- | --- |
| 100% | 55, then 2.0-3.7 | 59-60 throughout |
| 25% | 0.6-3.6; a separate 20 s run settled at 1.9 fps, 450 ms sim a picture | 10-60 |
| 12% (two builds at once) | 0.5-3.0 | 10.0-13.7 past the first second (1.8 in the first) |
| 6% | 0.4-0.9 | 5.5-8.4 past the first second (1.7 in the first) |

- Failed on main before the fix: the wall-clock race runs. They fell to about 2 fps, as the
  player saw.
- The 100% "after" column is the tick cut plus the bound together.

## What changed

- Game-sim searches (eco.rs, flight_search.rs, back_search.rs, ai.rs): the kept worlds now know a
  track's trees by a build number instead of reading each plant. Only the trunks a search
  touched are put back afterwards. The results are bit-exact.
- `CatchUp` in pace.rs, used by ride.rs: the ticks before a picture stop once they have taken one
  tick's time. If the last picture took longer to draw, they stop after that time instead.
  - A PC whose ticks take up to half their 33 ms loses no speed, however slow its pictures.
  - Between half and the whole 33 ms, with slow pictures too, the game now slows a little where the
    old rule kept full speed at fewer pictures (by hand: 25 ms ticks, 60 ms pictures: 0.74 of the
    speed at 7 fps, against full speed at about 4). Chosen: the picture is what the player lost.
  - A PC that cannot keep up runs the game slower than real time.
- Not applied with `--steady-clock`, or online. Online is checked live, since a ride can go
  online midway. Both keep the old behaviour.
- Slow drawing notice (ride_hud.rs, screen.rs, game-render gpu.rs `draws_on_cpu`):
  - It shows when the GPU was asked for but the window has a CPU adapter, or it fell back to
    software drawing.
  - A CPU adapter is spotted by device type or by name: swiftshader, llvmpipe, basic render,
    software. The name rule follows opentennis' graphics.rs.
  - It shows for the first 12 seconds of a ride: "Running without your graphics card. The game
    will be slow. Update your graphics driver, then restart."
  - It does not show when the player chose `--renderer software`.
  - It shows on computers only, not on phones or in browsers.
- New check in kept_world.rs: it compares the collidables handed back after a search with a
  fresh build. It fails when the trunk reset is taken out. The first version compared the wrong
  list, and was corrected.

## After

Race `--timings`, the unchanged and the final build run at once beside each other (so the machine was loaded),
four riders. Sim ms a frame / worst whole frame ms, before -> after:

- nat01 race: 47.22 / 205.02 -> 9.39 / 59.91
- nat05 race: 36.45 / 131.08 -> 4.47 / 24.05
- nat02 race: 24.08 / 109.66 -> 6.97 / 20.24
- sx01 race: 12.02 / 113.44 -> 11.41 / 87.28 (few plants, so little to gain)
- nat01 free ride: 12.65 / 53.07 -> 2.78 / 27.60
- free06 free ride: 2.97 / 15.37 -> 2.18 / 14.40

`--trace-hash` on every tick of those six rides (450, 450, 450, 900, 600 and 600 ticks):
identical before and after.

Pace unit test, `ticks_too_slow_for_their_time_still_let_the_picture_through`. It runs the loop
with both rules, 8 ms pictures, 60 s. Slowest picture's rate, old -> new:

- 36 ms ticks: 1.8 -> 22.7 fps
- 40 ms ticks: 1.8 -> 20.8 fps
- 60 ms ticks: 1.5 -> 14.7 fps
- 100 ms ticks: 1.1 -> 9.3 fps

Game speed against the wall, old -> new: 0.89 -> 0.76, 0.80 -> 0.70, 0.54 -> 0.49, 0.33 -> 0.31.

- The old rule's 60 s average is 4.6, 4.7, 3.5 and 2.3 fps. That average includes the build-up,
  so the test asserts on the slowest picture instead.
- The old rule stays in the test as the before side. It asserts under 2.5 fps, and shows the bug
  on main at 1.8 fps.

Checks:

- pace unit tests: 22 pass.
- ride_hud: 106 pass.
- game-render CPU adapter test: passes.
- game-sim search tests: pass.
- openmx tests all pass: one_fps, fixed_rate, smooth_picture, hud, race_menu, race_warning,
  race_map, netplay, lobby, online_riding, online_put_back.
- The notice was looked at in two real windows at 1280x720 on private displays. One used Mesa's
  llvmpipe adapter. The other had no GPU and fell back to software. Both show the notice, clear
  of the score, radar and speed. Pictures are not committed (game content).

## Tried that failed

- The planned slow test machine (a ThinkPad T490) could not be reached: name lookup failed. So
  the slow CPU was made here with a CPU quota instead.
- The first two versions of the unit test's expected numbers were wrong. They used the 60 s
  average instead of the settled rate.
- The first version of the kept_world check compared the wrong list. It was corrected (see above).

## Spec review

- Found a doc comment left over the wrong test function: fixed.
- Raised the speed trade above: kept, and written down.
- Noted that the unit test runs a copy of the ride's loop. The real loop is what the wall-clock runs
  above ride.

## Not verified

- The player's own PC. Hardware unknown, no log. So it is not known which cause was theirs, or
  whether they had a CPU adapter.
- A real low-end PC.
- Windows itself, including its Basic Render Driver. Only the name and device-type rule is unit
  tested.
- Online play on a slow PC keeps the old behaviour and can still lock near 2 fps. The follow-up is
  B169.
