# B89: the sound comes back after a stream error, a stall or a poisoned mixer

The user reported that the sound sometimes cuts out completely on their PC, and thought it started with the music change. No logs were kept, so we do not know if any of the causes below is what they hit.

- Two new tests in `crates/openmx/tests/audio.rs` reproduced the sound dying for good. Both failed before the fix.
  - `b89_a_stream_cut_off_opens_again`: the desktop output was opened, then the process's own PipeWire client was destroyed (as a PipeWire restart or device loss would). The mix never moved on for 15 s. The error "`alsa::poll()` returned POLLERR" was printed 54,375 times in one run.
  - `b89_a_poisoned_mixer_sounds_again`: a thread panicked while holding the Mixer lock. The device then wrote silence for ever.
- Music code was checked for panics: `Music::mix`, song end and switch mid-buffer, the Adpcm and Pcm streams, music packs, and Songs From switches. No panic was found there.
- One edge was found in the menu music loop (`mix_menu_music`). A place past the loop's end, or a step longer than the loop, could index past the end. Fixed: a place past the end goes back to 0, and the wrap is now a while loop.
- The cpal 0.16 ALSA backend keeps calling the error callback after a write error, and never checks the drop flag. So dropping a broken stream could hang. The desktop now closes a broken stream on its own thread, "sound-close".

Fix in `crates/openmx/src/audio.rs`:
- `feed()` is now the one fill used by the device stream and the Linux pipe fallback.
  - A poisoned mixer is taken back, and the shell prints one "sound: a panic left the mixer poisoned; mixing on" line.
  - A panic inside the mix makes that buffer silent. Two in a row restart the mix: voices stop, the next song plays, and the menu loop starts from the top.
- The cpal data callback catches panics and no longer unwraps a poisoned lock.
- The output thread keeps its stream open (KeptOpen).
  - A stream is closed and opened again if its error callback fired, or if it pulled no buffer for 2 s (40 wakes of 50 ms). The stall check is skipped while Android stands the stream still, and for a stream that has pulled nothing since it opened (a paused sink), so it cannot reopen every 2 s. That rule came from the review.
  - A failed open retries every second, and says so once.
  - Each stream prints its error once (still to stderr, as before), not thousands of times.
- The pipe fallback no longer quits its thread when the mixer is poisoned.

Checked:
- `b89_a_shorter_menu_loop_plays_from_its_start`: with the new guard switched off it fails ("index out of bounds: the len is 220 but the index is 14112"); with it, it passes.
- All 8 B89 tests pass after the fix:
  - the two tests above;
  - `b89_the_feed_takes_a_poisoned_mixer_back`: a tone is heard after the poison, and the poison is cleared;
  - `b89_a_panicking_mix_starts_over`: a song whose stream panics gives one silent buffer, a restart on the 3rd, then the next song is heard;
  - `b89_a_failed_or_stalled_stream_is_opened_again`: a fake stream reopens at once, retries 1 s apart, and reopens after a stall of 40 wakes but not while standing still;
  - `b89_the_device_stream_opens_again`: a real device stream marked failed is reopened and pulls the mix;
  - `b89_music_plays_across_a_song_change`: short songs change over and over, and every buffer sounds.
- The cut-off test ran 4 more times after the fix. Each run recovered in about 2.3 s, always through the stall check ("the device stream stopped pulling the mix; opening it again"), not the error path.

**Not verified**
- A real `systemctl --user restart pipewire`, or suspend and resume. Those would cut the user's desktop sound and other agents' captures on this shared machine. The client destroy is the same cut seen from the process's side.
- Windows, macOS, iOS and Android builds. `cargo check --target aarch64-linux-android` fails here: "can't find crate for `core`" (the system rustc has no Android std). The Android stand-still path after a reopen is untested.
- The iOS output still writes silence on a poisoned mixer; the task was about the desktop, so it was left as it was.
- The device tests print "skipped" and pass on a machine with no sound device or no PipeWire; here they ran for real.
- If cpal's drop of a broken stream does hang, each reopen leaves one "sound-close" thread behind. Not seen in the test runs.
- The user's own cut-out cause. With no logs, it is not known.

Next: if the sound cuts out again, read the shell's stdout for the "sound:" lines. Each case now prints one.
