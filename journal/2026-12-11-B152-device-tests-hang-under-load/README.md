# B152: the b89 device tests hang under load

Result: fixed. The hang reproduced on main's code. After the fix, 800 copies under load all passed.

## The bug

- From T57's load run, a copy of the audio test binary hung.
- `b89_a_poisoned_mixer_sounds_again` ran past 60 s and held `B89_DEVICE`.
- `timeout 300` killed it.

## How it was run

- Script: `load.sh` in this folder. It is T57's load run.
  - 8 copies at once.
  - A busy loop on all 32 cores.
  - Filter: `b89_ --include-ignored --test-threads=4`.
- Each copy runs under `watch.py`.
  - A copy past 90 s gets every thread's stack dumped with `eu-stack`: 3 dumps, 5 s apart.
  - Then the copy is killed.
  - `watch.py` sets `PR_SET_PTRACER` on the copy, since `ptrace_scope` is 1 here.
- Run it with `bash load.sh <audio test binary> <rounds> <log dir>`.
- The binary is copied out of `target` first, so a rebuild does not change it.

## Before (main's code)

- 10 rounds: no hang, 80 copies.
- 60 more rounds: one hang, round 32 copy 4.
- That is 1 in 560 copies across both runs. T57 saw 1 in 80.
- This time the stuck test was `b89_a_stream_cut_off_opens_again`. It had "has been running for over 60 seconds".
- Log and stacks: `before-stuck-r32-c4.log` and `before-stuck-r32-c4.stacks`.

### What the stacks show

- All 3 dumps look the same, from 90 s to 101 s.
- The test thread is in the drop of the sound output (`audio::Output`).
- It waits to join the thread that keeps the sound.
- That thread is in `KeptOpen::tend`, then `DeviceSound::start`, then cpal `build_output_stream`.
- Then ALSA `hw_params`, then `snd_pcm_prepare`.
- Then `pthread_cond_wait` in PipeWire's ALSA plugin.
- The open waits for ever. Nothing sets a time limit.
- The test holds `B89_DEVICE`, so every later device test waits too.

### Same path, other test

- T57's hang in `b89_a_poisoned_mixer_sounds_again` fits the same path.
- Under load, the device fails a stream by itself.
- The keeping thread opens it again.
- That open can block.

### The shell has the same bug

- The shell's quit drops the sound output.
- The sound would stay out for good.

## Fix

- New `audio::open_within(open, limit)`.
  - It runs a device stream's open on its own thread, named "sound-open".
  - After the limit it gives up with "the device did not open within N s".
  - An open given up on is left behind. If it opens later, its stream is closed.
- New `DeviceSound::start_within(rate, fill, limit)`, Linux only. It uses `open_within`.
- `audio::OPEN_LIMIT` is 5 s.
- On Linux, the keeping thread opens through `start_within`. That covers the first open and each reopen.
  - A given-up open counts as a failed open.
  - `KeptOpen` tries again a second later.
  - Other platforms are unchanged.
- Test `b89_the_device_stream_opens_again`:
  - It opens through `start_within`.
  - It waits up to 15 s for the reopen, using a new helper `b89_opened_again_within`.
  - The helper calls `tend` every 50 ms. The first `tend` no longer has to open it.
- New test `b152_an_open_that_never_returns_is_given_up_on`. No device needed.
  - An open that never returns is given up on after its limit, 300 ms.
  - When it ends after all, the late stream is closed.
  - An open in time comes back.
  - A failed open says why.
  - While 2 given-up opens still wait, a new one is turned away and never starts.
  - It holds `B89_DEVICE`, so its stuck opens don't turn the device tests away.

## Review fix: a cap on opens left behind

- The spec review found: a device stuck for good would leave one more stuck thread (and half-open PipeWire client) every ~6 s.
- Now at most 2 given-up opens may wait (`audio::LEFT_BEHIND_MAX`). Past that, `open_within` says "2 opens of the device are still waiting" and starts nothing. `KeptOpen` tries again a second on, as for any failed open.

## After (fixed build)

- 100 rounds of `load.sh`, 800 copies (before the cap).
- All 800 passed. Each copy passed all 8 b89 tests.
- None got stuck. Every copy finished in 1 to 3 s.
- With the cap: 10 rounds, 80 copies, all passed, none stuck (the brief's check).

## Not verified

- That the give-up path ran in the after run. Output is only captured on passing tests, so it is not known whether any open took over 5 s.
  - 0 in 800 after, against 1 in 560 before, is weak by count alone.
  - The proof is the stacks, plus the new deterministic test.
- Whether PipeWire's blocked open ever ends by itself. It was still blocked at 101 s, when the copy was killed.
- Windows, Mac and Android still open without a time limit. They are not this bug's platform, and they cannot be run here.
