# T50: make `nothing_read_after_a_mark_reads_as_nothing` robust

## What it raced

The test took a read mark from `/proc/self/io` and looked again right after, expecting no
bytes read in between. `/proc/self/io` adds up the reads of **every thread** in the process.
The other unit tests in the same binary run on other threads and read files. Under load, one of
them read something between the mark and the look in every one of the 20 retries, so the test
failed. On its own it passed.

## The fix

- `crates/openmx/src/stages.rs`: the file reading is now in two small helpers that take the io
  file's path (`bytes_read_in`, `bytes_read_mark_in`). `bytes_read` and `bytes_read_mark` still
  read `/proc/self/io`, so the game's behaviour is unchanged.
- The test reads `/proc/thread-self/io` instead: the same text, but only the calling thread's
  own counters. Other threads cannot change it. The retry loop is gone; the test now asserts
  every one of 20 tries reads nothing.

## Checks

- `cargo test -p openmx --bin openmx stages::tests`: 5 passed.
- Whole test binary (415 tests at once, the load that broke it) run 5 times back to back:
  411 passed, 4 ignored, 0 failed each time; this test passed in all 5.

## Not verified

- Non-Linux: the test is Linux-only, as before.
