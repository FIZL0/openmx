# T87: the device stream test through the new stream failing by itself

T87 runs the check T83 skipped: see `b89_the_device_stream_opens_again` pass when the device fails the new stream by itself. In T83's 40 load runs that never happened.

## What I did

- Did not wait for load to bring it about. Made it happen instead.
- New test `t87_the_device_stream_opens_again_when_the_new_one_fails_too` in `crates/openmx/tests/audio.rs`.
  - It is the T83 test's steps, with one added: right after the reopen, the new stream is failed.
  - A device error (POLLERR) and `DeviceSound::fail` set the same "failed" flag. So from the test's view the case is the same as T75's merge gate.
- The old check ("the new stream is not broken") would fail at that point. The T83 steps go on: the mix-moving check opens the stream again and the mix moves.

## Checks

- `cargo test -p openmx --test audio -- t87_ b89_the_device_stream --nocapture`: 2 passed, on the real sound device (not skipped).
  - The log shows "the device failed the stream by itself; opened again" in the T87 test.
- The T87 test run 10 more times alone: 10 of 10 passed, each through the second reopen.

## Not verified

- A real POLLERR from the device on the new stream was still not seen. The test sets the same flag by hand. Forcing a real one would mean breaking the desktop's PipeWire under the person's session.
- The gate (`./kit display cargo test`) runs in `agent-runner done`.
