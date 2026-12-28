# T109: the Windows check with no graphics driver (nat01, 4 riders)

Outcome: not run. It waits on a person with a real Windows PC. No code changed.

## The task

- Run B171a's skipped check on a real Windows PC with no graphics driver.
- Track: Seneca Butte (nat01), 4 riders, Show FPS on.
- Expect about 4 fps and a whole picture.

## 2026-12-27: machines tried

- This machine: Linux.
  - It has a leftover Windows boot entry, but no Windows partition.
- omarchy-desktop: reachable over ssh, running Linux.
  - It also has a Windows install beside Linux.
  - Its Windows Boot Manager entry is there, and its boot files are on the EFI partition.
  - The boot settings file was last changed 2026-12-19.
  - It has NTFS disks.
  - Its card is a Radeon RX 9070-series.
  - Whether that Windows starts was not tested.
  - T97's journal saw the NTFS disks but no Windows boot files.
- Work laptop (Windows): offline, last seen 4 days ago, ssh timed out.
  - It is a work machine, so a person decides on its use.
- Steam Deck: ssh timed out. It runs Linux anyway.
- ThinkPad T490: name did not resolve. Offline 9 days. It runs Linux anyway.
- Mac: key refused. It runs macOS anyway.
- NAS: ssh host key check failed. Not bypassed.
  - At most it could host a virtual machine.

## Why the desktop was not restarted into Windows

- It was in use: 3 sessions, high load.
- Restarting it needs a password for sudo.
- Once in Windows, there is no known way to reach it from here.

## Why no virtual machine run

- B171a already ran it in a Windows 11 VM, at 3.4 to 4.7 fps.
- A repeat does not answer this check.

## The release

- Release 0.35.0 contains B171a's fix (checked with git merge-base against 37a2579bd).
- The person can use the released zip.

## A PC with a card can stand in

- Disable the card in Device Manager.
- Windows should then fall back to the Basic Render Driver.
- This is expected, not tested here.
- The game's "Running without your graphics card" notice would confirm it.
- The steps end by enabling the card again.
- The menu steps come from T97's ask. They were not walked through on Windows in this task.

## Not verified

- The whole check: it needs hands on a real Windows PC.
- That disabling the card gives the Basic Render Driver.
- That the desktop's Windows starts.
