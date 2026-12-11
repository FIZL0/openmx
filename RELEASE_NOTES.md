<!-- What's new since the last release, for players, in plain English: one "- " line per change. tools/release.sh puts this in the release and empties it. -->
- New "16-Bit Colour" setting in Graphics brings back the original's dithered 16-bit look. It is off by default.
- MX vs. ATV stadium camera flashes are back: about 10 at a time from each track's crowd, with bursts at a top-3 finish and when you land a trick. They no longer wash out SX04's crowd in software rendering.
- The sun flare is now as bright as the original's.
- MX vs. ATV plants and bushes look like the original: they are lit the same way, their cut-out edges match, and Glamis' bushes use their full-size texture on the GPU.
- Sharper picture when the render size is larger than the window, and models keep their detail above 448 lines.
- Auto render scale climbs back to the device's best scale instead of staying at an older, lower one.
- Fewer stutters at the start of a ride, because the renderer prepares its copy shaders up front.
- Disc maps placed in an open world now look the same on the GPU as when ridden alone, and ground paint layers turn correctly on the GPU.
- If a sound device never opens, the game no longer hangs. It gives up on the device after 5 seconds.
