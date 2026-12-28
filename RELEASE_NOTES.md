<!-- What's new since the last release, for players, in plain English: one "- " line per change. tools/release.sh puts this in the release and empties it. -->
- Uploading a mod to the mod store works again. Hugging Face, which hosts the store, changed how uploads must be sent, so uploads from most players were refused.
- When a mod upload fails near the end, Upload again skips the parts that are already on the store. If the store refuses an upload, you see its reason in plain words.
- MXA Track Studio tracks now come with their ground texture, props and stadium, and solid props stop the bike. Models you imported in Track Studio show their PNG or JPEG pictures. Tracks you already have in `mods/tracks` are updated by themselves. Stadiums and many props take their looks from the MX vs. ATV track mods you have installed; without them you get plain stand-ins.
- MX vs. ATV stadium camera flashes now burst as a stunt starts, landed or not, and for AI riders' stunts too, as in the original. Rivals who finish after the last player no longer set them off.
- After a crash, the rider's arms settle back on the bars as in the original.
- MX vs. ATV and Untamed quads crash more like the original: the riding controls let go at the moment of the crash, and the quad's weight shifts as it should.
