# T57: show the old `b89_the_device_stream_opens_again` fails under load

Result: done. The old test fails under load with the same error as T47's merge gate. The new test (from T53) does not.

## Why this check

- T53 made the test robust. It now tends the stream every 50 ms while it waits.
- T53 skipped one check: rebuild the old test and show it fails under the same load.
- T57 runs that check.

## How

- The old test body was added for the run as an ignored test, `t57_old_device_stream_opens_again`, in `crates/openmx/tests/audio.rs`, beside the new one.
- The old body waits with `b89_mix_moves_on`. Nothing tends the stream.
- After the run, the test was removed with `git restore`. It is kept, with the forced-failure tests below, in `temporary-tests.rs` in this folder: paste it into `audio.rs` to run it again.

## Load run

- Script: `load.sh` in this folder, new in T57 (run it with `bash load.sh <audio test binary> <rounds> <log dir>`).
- T53 kept no script. This one follows T53's journal: 8 copies at once, a busy loop on every core. T53 ran 5 rounds; this ran 10.
- The failing copy's log is `old-test-failed-r7-c8.log` in this folder.
- 8 copies of the audio test binary ran at once.
- Filter: `b89_ t57_old_ --include-ignored --test-threads=4`.
- A busy loop ran on every core (32).
- 10 rounds. Each copy ran under `timeout 300`.

Results:

- Old test: 1 failure in 79 runs (round 7, copy 8).
  - Error: "sound: the device stream failed; opening it again", then "the device stream is open again".
  - Then `alsa::poll()` returned POLLERR.
  - Panic: "the new stream pulls the mix".
  - This is the same failure as in T47's gate.
- New test: 79 of 79 ok.
- Round 8, copy 5 hung. Neither test finished in that copy. See below.

## Deterministic check

The device error is random. So two more temporary ignored tests forced the failure.

- The forced reopen gave a dead stream. It was a real device stream whose fill writes silence and never touches the mixer. It was marked failed with `fail()`, as POLLERR left it.
- Old body: FAILED "the new stream pulls the mix" after 10 s.
- T53 body: ok. `tend` sees the broken stream and opens a real one.
- Run: `./kit display cargo test -p openmx --test audio -- --include-ignored t57_dead_reopen`.
- Both temporary tests were removed after the run.
- In this version the old body's `assert!(!broken())` right after the reopen was left out. The injected dead stream is broken at once.

## Found: a hang (B152, critical)

- In round 8, copy 5, `b89_a_poisoned_mixer_sounds_again` ran past 60 s.
- It held the `B89_DEVICE` lock. Its own waits are 10 s each.
- `b89_the_device_stream_opens_again` and the old test waited behind it.
- `timeout 300` killed the process.
- This is a hang, not T53's race.
- Filed as B152 (critical).

## Not verified

- Why the round 8 copy hung. It is filed as B152. Nothing more was looked into.
- That the load matches T47's merge gate exactly: the gate's load is the other slots, which cannot be replayed. The match is the error: the same POLLERR on the reopened stream and the same panic line as T53's journal reports from the gate.
