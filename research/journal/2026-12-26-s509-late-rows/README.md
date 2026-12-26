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
- The merger finds these by ordering the distinct nodes across plays: one per tick, plus one extra on the put-back tick, which moves twice. Those rows are dropped too.
- free06-down play 7 was taken while the machine load was over 400. From about frame 2853 it is a different ride, so the merger leaves it out.
- S201's free09-ride2 and ride3 are one tape in C47's set, so they are merged into one ride3.

## Results

- free09-ride worst miss: 0.0039 ft (was 2.65).
- ride3 entries: 0.0024 ft.
- ride3 settled: 0.0034 ft.
- 11 jolts; put-back settles to the tick.
- RESULTS: TODO

## How to remake

- The headers of `capture/play_all.sh` and `capture/merge_all.sh` give the commands.
- Installed PCSX2 v2.9.192 refuses the tapes' savestates ("Failed to load state for input recording, unsupported version?"). They were made with 2.9.127.
- Used the cached 2.9.127 package, unpacked at the shared context's `pcsx2-2.9.127/`, through a kit.toml copy named by `KIT_CONFIG`.
- Copy speed NominalScalar 0.3.

## Not verified

- `a_full_whip_hangs_the_riding_body_as_the_originals` skips: context/c20 is not here.
- S201's free09-ride and free09-ride2 are not remade. The give test reads only ride3 of the three.
