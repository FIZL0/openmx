# B79 — MX World's flatbed trucks drawn where their collision is

reproduced: yes. On MX World (`world_mxu_free`), free09's road, the picture and the collision of the path cars came apart.

## The ask

- On free09's road, the user kept hitting invisible things behind the flatbed trucks.
- Screenshots: `.runner/uploads/20261205-100205-IMG_2759.png` and `.runner/uploads/20261205-100205-IMG_2760.png`.

## What was found

- On a world, the picture posed each path car itself. It used `Dressed::cars_near`, the clip on the scene's f64 clock, and the picture's own ground.
- The simulation poses the same car from its collision. The two are different calls.
- A single track already draws the simulation's pose (S81). Only worlds were off.
- On a flat floor over 400 s, free09's cabs and trailers drifted 1.1 to 1.9 ft. The drift grows with time.
- On the world, mid-ride, the old drawing put free09's cab 1.5 to 2.4 ft off its collision.
- On the first pictures of a ride, it was 61 to 91 ft off.
- Cars past 1500 ft were posed only every 4th picture. That added more drift.
- Other tiles were affected too: free07's ranger truck and water truck, and free11's trucks and police car.
- The trailers' collision (`free_trailerA/C/D.col`, the original's own files) reaches about 7 ft past the drawn deck's back.
- That is a lead-on lip. It is about 10.5 ft wide, slopes about 30 degrees, and rises from the road about 2.5 ft past the drawn end to the deck's height.
- It is the original's data. Without it the deck's back would be a wall, so it stays.

## What was done

- `crates/openmx/src/world_dress.rs`:
  - New `sim_pose` draws every world path car at the simulation's pose. It blends from the tick before, as a track's cars are blended.
  - `sim_pose` replaces `woken_pose`. Woken `HasPhysics` cars are covered by it.
  - A car not stepped yet (still at the origin) is posed by the picture until the first tick.
  - New `drawn_off` measures how far each drawn car stands from its collision. It checks the corners of a 12 x 90 ft box around each car.
- `crates/openmx/src/main/ride.rs`:
  - Uses `sim_pose` for every world car.
  - At the ride's end it prints `path cars drawn off their collision: N ft`, the most on any picture.
- `crates/openmx/tests/world_moving.rs`: new `free09s_trucks_are_drawn_on_their_collision`. It runs 600 frames headless, standing by free09's road, and asserts under 0.1 ft.
- `crates/game-sim/tests/moving_vehicles.rs`: new `a_bike_following_a_moving_trailer_meets_nothing`.
  - A bike sits 4 ft behind `free_trailerA`'s collision, moving at 20 ft/s, for 3 s. It meets nothing.
  - Started 8 ft inside the lip, it strikes the trailer 7 times. So the check can fail.

## Before and after

Before (old drawing put back for one run):

- The world test failed: "a path car was drawn 26045.34 ft from its collision". Cars not stepped yet were drawn at the origin on the first picture.
- With that guard in place, the drift was 91 ft at the start and 1.5 to 2.4 ft mid-ride.

After:

- 0 ft drift.
- All 4 `world_moving` tests pass.
- All 4 `moving_vehicles` tests pass.

## What failed along the way

- A first scratch print of the drift showed only the cars near the bike.
- The flat-floor scratch test then showed the drift grows with time.
- The first world measure counted cars not yet stepped. The fix would have drawn them at the origin for a picture. `sim_pose` now leaves those to the picture.
- A "behind the trailer" ride where the bike coasts slower than the trailer never reached it. It proved nothing. The bike now starts at 23 ft/s.

## Not verified

- Not ridden on a phone or in a window. Headless only.
- Not checked online. Each seat still draws from the first seat's simulation, as before.
- The lead-on lip still sits about 2.5 ft past the drawn deck's end, as in the original. A rider tailgating a truck closely will still meet it.
- The far-car stagger (every 4th picture) no longer applies to path cars on worlds whose tiles the simulation holds. That saved draw time is gone. Posing from the simulation needs no ground queries, so it should be cheaper. Not timed.
