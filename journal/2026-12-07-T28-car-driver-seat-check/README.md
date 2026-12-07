# T28: driver seat check for MX vs. ATV cars

Result: test fixed to match the shell. The test expected the wrong driver root after F102. No game code change.

## Answer

- The test is `a_switched_in_car_draws_its_chassis_on_its_own_camera` in `crates/openmx/tests/mxvatv_cars_drawn.rs`.
- It used to expect every car's driver root at the middle of the model's four seat nodes (MD175).
- Since B72 and F102, the shell roots the driver at the pelvis box in the pack's `.phy`. This happens when a steer clip plays unheld.
- The test now does the same check. It uses the pelvis box for cars with a steer clip. Otherwise it uses the seat-node seat.
- The golf cart uses the cart origin once F110 places its driver. Before that, it uses the seat-node seat.
- The "body in the cab" check always uses the seat-node seat. The pelvis box sits about 3 ft under the cab.
- With the F102 pack, the buggy root was 0, -0.2, 0. The old seat was 0.08, 2.90, -0.42. That is why it failed.

## Checks

- F102 pack, all five cars: green, 25 passed. Buggy draws on both renderers.
- Same pack with its `Rider` folder moved away: green.
- Pack removed: green. The test skips.
- The pack was taken out of the checkout again, as it was before.

## Not verified

- The golf cart driver may not have reached the "placed" state in these runs. The test accepts either state and does not check which one.
- The shots were not looked at by eye.

Next: none for T28.
