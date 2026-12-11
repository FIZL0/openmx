# T53: make `b89_the_device_stream_opens_again` robust

Result: the test now keeps the sound stream alive while it waits. It no longer stalls when the device fails a stream by itself under load. The 10 s limit and the forced-failure check are unchanged.

## Why it failed

- The test uses the real sound device (PipeWire through ALSA). The desktop and every other test process share it.
- T47's merge gate failed the test under load.
- The forced failure reopened fine ("the device stream is open again").
- The new stream then got POLLERR from the device by itself.
- The test waited 10 s on that dead stream. Nothing tended it, so "the new stream pulls the mix" failed.
- The shell's own keeping thread (`Output::start` in `crates/openmx/src/audio.rs`) tends the stream every 50 ms. It would have reopened it. The test did not.

## What changed

- `crates/openmx/tests/audio.rs`: new helper `b89_mix_moves_on_kept`.
  - It waits for the mix to move on.
  - It calls `KeptOpen::tend` every 50 ms, like the keeping thread.
  - It prints when the device fails a stream by itself.
  - Both waits in the test use it.

## Checks

- `./kit display cargo test -p openmx --test audio b89_`: passed, 8 tests.
- Load run: 8 copies of the audio test binary at once, 5 rounds, with a busy loop on every core.
  - 0 failures of 40 runs, none skipped.
  - The device failed streams by itself twice, in the sibling tests (POLLERR, and errno -9). Each was reopened.

## Not verified

- The old test was not rebuilt and run under the same load. The device error is not deterministic. So it is not shown that the old code fails this load run.
