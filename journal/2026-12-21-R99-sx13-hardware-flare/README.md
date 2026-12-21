# R99: why MX vs. ATV's Las Vegas (sx13) is bright round the sun on PCSX2's hardware renderer

Answer: the hardware renderer draws part of the flare on Las Vegas. It is not a sky glow the port lacks. So software minus hardware under-measures the flare on this track (it gives about 0.4 of it), and the port's gain of 1.64 stays as T62 found it.

## What I did

- Read T62's shots in `~/repos/openmx-mods/out/accuracy/sx13-t62-hw` and `-sw` (same three poses, same eye, 1367x1025).
- Looked at the same crop of the sun on both (`sx13-sun-high-hw-left-sw-right.png`).
- Looked at San Diego (sx04) hardware vs. software for contrast (`sx04-sun-up-hw-left-sw-right.png`).
- Ran R92's `profile.py` with the sun's place fixed at 316,182 on both renderers (its brightest-blur search picks the stand lights on the hardware shot).
- Read the toy lines in SX13.pak: a `[SunFlares]` block with one flare (SunFlare27, FlareAlpha 30, FlareScreenSize 250). The sky is a cube map (`sky89.cub`). The only "Sun" in the toy is the directional light; no glow object.

## Findings

- The hardware shot of Las Vegas has the flare's rays, fainter, and a soft glow at the sun. Same place and same ray fan as the software shot. A sky glow would have no ray fan. (Picture 1.)
- San Diego's hardware shot has no rays and no glow at all, as R91 found (picture 2). So on San Diego the hardware renderer draws none of the flare, and on Las Vegas it draws part.
- Numbers, sun-mid, luminance (hardware / software / port without flare, the last from T62):

| ring | hardware | software | port, no flare | hardware's share of the flare |
|---|---|---|---|---|
| sun | 250 | 255 | 194 | 92 % (clipped, says little) |
| r32 | 230 | 252 | 198 | 59 % |
| r48 | 220 | 232 | 204 | 57 % |

- That 57 to 59 % agrees with T62's total: software minus hardware was 0.38 of what the port adds, so the hardware shot holds about 0.62 of the flare.
- sun-edge was not read: its sun is not at 316,182 (that centre is for sun-mid and sun-high), so its rings say nothing.

## Why it draws part (not proved)

- R91: the game fades the flare by a z-buffer read-back sample (sample size 26 here), and the hardware renderer does not reproduce that read-back, so on San Diego and Glamis the flare is 0.
- On Las Vegas the same read-back seems to return a partial result, so the flare is drawn at about 0.6 of its strength. That fits a visibility fraction in the fade. I did not read the GS draw list or shoot with the flare off, so the mechanism is a guess; the part drawn is measured.

## For the people using these numbers

- Software minus hardware is a valid flare measure on Glamis and San Diego (hardware draws 0 there). It is not on Las Vegas: it gives about 0.4 of the flare there.
- On Las Vegas, T62's method fits better as: original flare = software minus the port's no-flare sky. T62's whole-picture match within 2.2 % then says the port's strength is right on this track too.
- Nothing to fix in the port.

## Not verified

- The mechanism (read-back fraction). Needs a GS dump of a Las Vegas hardware frame or a shot with the toy's flare off; neither was run: the kit copy was not started in this session (the shots from T62 answered the question asked, hardware drawing part of the flare).
- The hardware's share of 57 to 59 % uses the port's no-flare luminance quoted from T62's README, not re-measured: the port's shots are not in the shots folders (only the originals are).
