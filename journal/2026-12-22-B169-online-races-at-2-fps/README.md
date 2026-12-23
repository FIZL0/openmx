# B169: online races on a slow PC could lock near 2 fps

- Online, a PC too slow for its ticks now draws between them, as offline since B167.
- The machines still agree. The game runs slower there instead.

## What was wrong

- Online ran every owed tick (up to half a second of them) before each picture.
  B167 bounded that offline only.
- Also found: when a slow PC falls more than 500 ms behind, its clock forgets that time.
  The online session was never told. So after the slow stretch, the PC stayed about 30 ticks
  (1 s) behind the others for the rest of the ride.
- Why P52's check missed it:
  - P52 forced a slow picture (a headless ride drawn at 5 fps) with cheap ticks.
  - It never made a tick cost more than the 33 ms it stands for. That is the only case that
    locks.
  - It also rode offline.

## Reproduced before the fix

- Failed on main (1bb7d790b).
- Two local shells on nat01. Host free, guest held with a CPU quota.
- At 12% of one core, 600 ticks: the guest's fps, second by second, fell to 1.7-2.0 again and
  again. Mean 3.6. The host ran at 60.

## What changed

- `ride.rs`: the limit on ticks before a picture (CatchUp) holds online too. The steady
  clock (`--steady-clock`, for tests) still leaves it out.
- `pace.rs`: `Pacer::forgotten` counts the ticks forgotten.
- `pace_kept` (`online.rs`, `net/mod.rs`, `rollback.rs`) tells the session about those ticks and
  about any backlog.
- `rollback.rs` gate:
  - Forgotten ticks are owed and run later, at most 40 (OWE).
  - A second tick runs in a call, but only once the PC keeps up again.
  - While it is late, and for 30 calls after time was forgotten, a call runs one tick at most.
    Otherwise the second tick would hold the picture back.
- Ticks forgotten while the session waits (a peer loading, a restart) are dropped on purpose.

## After

Matched pairs ran at the same time on the same machine. 330 ticks, `two.sh` with the quota dealt
every 10 ms. The guest's fps after its first second: mean, with the slowest in brackets. Ride
seconds are on the guest's clock.

| Guest CPU | Before | After |
| --- | --- | --- |
| 12% | 4.3 (1.9), 14 s | 13.9 (12.4), 17 s |
| 8% | 3.4 (1.6), 19 s | 11.5 (7.1), 27 s |
| 6% | 2.6 (1.5), 29 s | 8.5 (5.5), 39 s |

- 0 desyncs in all of them.
- Longer runs after the fix (370, 400 and 500 ticks): host and guest had the same state hash
  before tick 300, `0xbec77b68085232ad`.
- The three idle-enough pairs at 14% gave the same hash before and after the fix, on both
  machines.
- Both machines slow (12% and 10%, quota at the usual 100 ms period):
  - Before: 2-6 fps on both once the ride ran.
  - After: 10 fps on both. That 10 is the quota's own rhythm (see below).
  - Same hash.
- The cost: while a PC is slow, the ride takes about 20 to 40% longer than before. The others
  wait for it.

Unit check, `tests/online_slow_pc.rs`:

- Two sessions with the real pacing, on a made-up clock. The guest is slow for 12 of 28 s.
- Columns: longest time between pictures, then ticks apart 12 s after the slow stretch. Each
  before -> after.

| Tick length | Longest gap between pictures | Ticks apart at 12 s |
| --- | --- | --- |
| 40 ms | 648 -> 48 ms | 33 -> 1 |
| 60 ms | 908 -> 68 ms | 34 -> 0 |
| 100 ms | 1208 -> 108 ms | 29 -> 1 |

- Every settled tick's state hash is equal on both.
- The old rule stays in the test as the before side. It runs a copy of the ride's loop
  condition. The real loop is what `two.sh` runs.
- During the slow stretch, the others can still run up to the 40-tick window ahead, as before.

## How to run it again

- `two.sh BIN OUTDIR 400% 12% nat01 370 PORT host,g --online-script 5:gas`
- It prints the fps and the hashes. It fails on a split or a desync.

## Tried that failed

- First version: right after time was forgotten, the backlog looked clear. So a slow PC still ran
  two ticks in one call: 88 ms between pictures at 40 ms ticks. Fixed by the 30 calls.
- Quota at its usual 100 ms period: the shell freezes and wakes ten times a second, and its fps
  locks to exactly 10. One matched pair at 10% that way gave 11.5 before and 10.0 after. That
  proved nothing. Hence the 10 ms period.
- One old-build run had two different hashes and 0 desyncs. That was not a desync. The guest
  loaded so slowly that the host gave up after 20 s, and each ride ran alone. `two.sh` now fails
  on that.

## Spec review

- Nothing blocking.
- It asked for a note on ticks forgotten while waiting. Added.
- It asked for the script to judge its own output. Done.

## Not verified

- A real slow PC. The ThinkPad T490 could not be reached (`ssh: Could not resolve hostname`), so
  a CPU quota stands in.
- Windows, a GPU window, and play over a real network. Only headless shells on one machine, on
  localhost.
- Online with more than two machines, one of them slow.

## Other checks, all pass

- netplay, netplay_browser, lobby, online_car, online_riding, online_put_back, markers_online,
  fixed_rate, smooth_picture, one_fps.
- The 22 pace unit tests.
