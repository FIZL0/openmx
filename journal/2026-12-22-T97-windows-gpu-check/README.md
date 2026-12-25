# T97: the Windows graphics-card check (nat01, 4 riders)

Outcome: still not run. 0.34.0 is out, so it now waits on a person with a physical Windows PC with a graphics card.

## 2026-12-25: 0.34.0 is out

- v0.34.0 contains F125 (checked with git tag --contains).
- The released openmx-windows-x86_64.zip was downloaded.
  - Its checksum matches SHA256SUMS.
  - Its openmx.exe holds the log's texts: openmx-log.txt, gpu adapter, riding:, slow ride.
  - It was not run.
- The release notes list fixes for the arrow keys and for keyboard focus after the disc pick. These are the Windows bugs T93 met in the menu.
- The private network was checked again.
  - The only Windows machine, the work laptop, is offline. It was last seen 2 days ago.
  - SSH was not tried again this time.
- On screen, National01 is called "Seneca Butte" (Race, National). The ask uses that name. The log still says nat01.
- Each start makes a new log. The last one is kept as openmx-log-previous.txt. The ask says to copy it before reopening the game.
- The steps were read from the menu code. They were not walked through on Windows.
- The steps for the person are in the task's ask file.

## The PC

- No physical Windows PC with a graphics card was available.
  - The only Windows machine on the private network is a work laptop.
  - It was offline, about an hour since it was last seen, and SSH timed out.
  - It is a work machine, not one of this project's devices. A person should decide whether it can be used.
- The one device listed for this project, the ThinkPad T490, runs Linux.
- This machine has no Windows disk.
  - The Linux desktop has three NTFS disks, but the only EFI partition seen is on its Linux disk.
  - The disks were not opened. Nothing was rebooted.
- T93's Windows 11 virtual machine was not used again. It has no graphics card, so it cannot answer this.

## Why it waits for the release

- Done: 0.34.0 is out and has F125.
- The latest release, v0.33.0, does not have F125 (checked with git merge-base).
  - Without F125 it writes no openmx-log.txt on Windows.
  - F125 is on main, so the next release made from main will have it.
- V172 waits on B166, a question to the person about publishing 0.33.1.
  - If V172 closes without a release, wait for the next release after it.
- Trap: `agent-runner --until version:X.Y.Z` checks agent-runner's own version, not openMX's. Do not use it to wait for an openMX release.

## When the release is out: what to ask the person

- Replaced: the ask file now holds these steps.
- Try the PC over SSH first, in case one is reachable by then.
- Steps:
  1. On a Windows PC with a graphics card, download the new release's Windows build.
  2. Double-click openmx.exe. Pick the disc image if asked.
  3. Turn on Show FPS in Settings, Graphics.
  4. Race National01 with 4 riders for a minute or more.
  5. Quit. Open %APPDATA%\openmx and send back openmx-log.txt, the frame rate seen, and the PC's model.
- What to read in the log:
  - The version line.
  - The gpu adapter line. It should name the real card, not Microsoft Basic Render Driver or Cpu. Check its driver too.
  - The `riding: nat01, riders 4 (...)` line.
  - Any `slow ride:` lines. The game writes them when the frame rate is under 20 fps.

## Not verified

- The whole check: no reachable physical Windows PC with a graphics card.
- No code changed.
