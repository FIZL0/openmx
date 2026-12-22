# T83: the device stream test under load

Task T83 made `b89_the_device_stream_opens_again` robust. It failed under load in T75's merge gate and passed alone.

## What failed

- The gate log (`.runner/merge-gate.log` in the main checkout) showed:
  - "sound: the device stream failed; opening it again"
  - "sound: A backend-specific error has occurred: `alsa::poll()` returned POLLERR"
  - "sound: the device stream is open again"
- Then the test panicked at `audio.rs:3277`: `assertion failed: !kept.sound.as_ref().unwrap().broken()`.

## The race

- The test uses the real sound device. The desktop and the other test processes share it.
- Under load, the device can fail a freshly opened stream by itself (POLLERR), at any moment.
- The check right after the reopen was "the new stream is not broken".
- That check read the device's self-failure as if the old failed stream were kept.
- T53 already made the mix-moving checks reopen on such self-failure, as the shell's keeping thread does. This one check was left behind.

## The fix

- Dropped the "new stream is not broken" check, and the `use audio::Opened` import it made unused.
- The test now checks that the kept stream is there.
- The reopen itself is what `tend` returned true for.
- Whether the new stream works is left to the next check, "the new stream pulls the mix". That check already reopens if the device fails it too.
- No timeout was widened.
- No product code changed.

## Checks

- `cargo test -p openmx --test audio b89_`: 8 passed.
- With `--nocapture`, the test used the real device. It was not skipped.
- `load.sh` (8 copies at once, 5 rounds, beside 4 busy loops):
  - failed 0 of 40 runs
  - the device failed a stream by itself in 0 runs
  - 0 skipped

## **Not verified**

- The exact POLLERR-on-the-new-stream case did not happen in the load runs here. So the fixed test was never seen passing through that case.
- The reasoning comes from the gate log.
- The gate (`./kit display cargo test`) runs in `agent-runner done`.
