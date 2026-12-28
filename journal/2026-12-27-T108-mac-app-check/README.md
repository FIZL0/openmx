# T108: the Mac app's keys, picture and sound

Not checked on a Mac. It needs the person, because the only Mac is theirs and off limits to agents.

## What I did
- Check asked: on an unlocked Mac, open the Mac app of 0.34.0 or newer. Arrow keys move the menu. A race looks smooth and has sound.
- Newest release is 0.35.0.
- Downloaded its `openmx-macos-arm64.dmg`. SHA-256 matches SHA256SUMS. Did not open the dmg's contents.
- The arrow-key fix (B170, commit 0d3bb2b8f) is in tags v0.34.0 and v0.35.0.
- Read the key path:
  - macOS key numbers 0x7b to 0x7e
  - winit's arrow names (third_party/winit/src/platform_impl/macos/event.rs:605)
  - crates/openmx/src/key_codes.rs
  - crates/openmx/src/gpuwin.rs:88
- key_codes has 2 unit tests. They pass on Linux.
- Mac sound goes through cpal's CoreAudio (crates/openmx/Cargo.toml). Read only.
- Wrote the by-hand steps for the person (marked CONFIRM).

## Tried
- `ssh` to the Mac by its short name. The name does not resolve from here. The access notes say the Mac is off limits to every project but one, even for read-only checks. Mac-only checks stay with the person. So no address was tried.
- Earlier runs on that Mac: T98 ran 0.33.0 there on 2026-12-22, locked. T104 was later refused its key.
- No other Mac. The hosts are Linux machines, a NAS and a Windows VM.
- The iOS Simulator runs the iPhone app, not the Mac app. It says nothing about this check.

## Not verified
- Arrow keys, smoothness and sound in the released Mac app. Needs an unlocked Mac with someone looking and listening.
- The first open through Gatekeeper from a browser download.
