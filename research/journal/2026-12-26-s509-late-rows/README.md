# S509: late rows in the bones captures

2026-12-26. Task: `./kit plan S509`.

The riding model misses no ride event. The captures were wrong.

- The watchers (S74's `bones_watch.py`, S201's `entry_watch.py`) file a row under the frame counter they read.
- When a watcher is slow, the game has already run tick f+1 while the counter still reads f.
- Row f then holds f+1's data, and row f+1 holds it again.
- The port, carried over those rows, takes a double step and then none.
- `settle` cannot see this, so the files said "torn 0".
- C47's files have 7 to 34 such rows each.

Where it showed: part 2, node 4, up to 2.65 ft off. Entries 0.0601 and 0.134 ft off, and 306 gives off.

The worst misses sit on the late rows:

- free06-ride, frame 3039
- free09-ride, frame 2635
- ride3, frame 2707, behind the 0.0601 entry
- free06-down, frame 3121, behind the 0.134 entry

## What changed

- Bounds: not changed.
- `ragdoll_riding.rs` (the riding model): not changed.
- `riding_spring.rs`: new `read_on_time`. It fails and names the frames when a capture has late rows. It caught all of C47's bad files.
- `capture/play_all.sh`: plays each of C47's six tapes several times. A .p2m2 plays the same each time.
- `capture/merge_plays.py`: drops late rows. For each frame it keeps a row that at least two plays share, byte for byte. It refuses to write if a frame has none.
- `capture/merge_all.sh`: runs the merge for all six.

## Wrecks and odd plays

- In a wreck the bike's node moves at the very start of a tick. A row can be late in `bike.node` alone.
- Ordering the distinct nodes across plays showed it: one per tick, plus one extra on the put-back tick, which moves the bike twice.
- So where plays part on the node, the merger drops a row that already has any play's f+1 node. On the wreck's last tick the put-back writes over that node, so there it keeps the node a late read files under f-1.
- free06-down play 7 was taken while the machine load was over 400. From about frame 2853 it is a different ride, so the merger leaves it out. free06-downchord play 9 was another ride too.
- S201's free09-ride2 and ride3 are one tape in C47's set, so they are merged into one ride3.

## The chord's early ghost start

- The chord is taken in a tick's input phase (S74). In a tape's rows that phase has run while the counter is still on the tick before: chord latch (`bike.14d0`) up, ghost at 3.0, bike on the put-back spot, body still the tick before's. No play shows that row without it.
- `rider_anim.rs` told the chord from the wreck clock by a ghost that starts below 3.0, so it took these for the clock's and failed (free06-ride 3049). Its reader now gives a row with the latch up the ghost of the row before: the start is the next row's.

## Results

All of riding_spring, rider_anim and motion pass on the merged captures, with S74's own counts: 2695 ticks, 7 chord and 2 clock put-backs, 3 wreck entries, 18 held ticks.

- free09-ride worst miss: 0.0039 ft (was 2.65).
- ride3 entries: 0.0024 ft.
- ride3 settled: 0.0034 ft.
- free06-ride: 0.0037 ft (was 2.40).
- free06-downchord: 0.0139 ft.
- free06-down and free09-down: 0.0073 and 0.0054 ft, but 0.142 and 0.130 ft in the first ticks after the wreck clock's put-back (3076, 2682). That is inside the old 0.2 ft bound, and it is on clean rows: a small real difference, filed as R107.
- The give: 11 put-backs and 14 jolts pass.

## How to remake

- The plays and the merged captures are in the shared context: `s509/`, `s74/`, `s201/`.
- The headers of `capture/play_all.sh` and `capture/merge_all.sh` give the commands.
- Installed PCSX2 v2.9.192 refuses the tapes' savestates ("Failed to load state for input recording, unsupported version?"). They were made with 2.9.127.
- Used the cached 2.9.127 package, unpacked at the shared context's `pcsx2-2.9.127/`, through a kit.toml copy named by `KIT_CONFIG`.
- Copy speed NominalScalar 0.3, then 0.12: other work had the machine's load at 400, and the slower copy gave far fewer late rows. It took 5 to 17 plays a tape; a quiet machine should need 3 or 4.

## Not verified

- `a_full_whip_hangs_the_riding_body_as_the_originals` skips: context/c20 is not here.
- S201's free09-ride and free09-ride2 are not remade. The give test reads only ride3 of the three.
