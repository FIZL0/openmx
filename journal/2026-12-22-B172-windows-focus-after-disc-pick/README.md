# B172: on Windows the game window has the keyboard after the first-start disc pick

## The PC

- Not a physical Windows PC.
- Used instead: real Windows 11 in a throwaway KVM virtual machine (docker image dockurr/windows).
  - 8 threads, 16 GB, no graphics card, so Windows drew on the CPU.
  - Run on this Linux desktop.
- Keys were sent through QEMU's monitor (sendkey).
- A small PowerShell watcher logged the foreground window every 100 ms.
- "Before" is the player build (`tools/build.sh windows`) of main at 1bf4030, before the fix.
- "After" is the same build with the fix.
- The VM and its image were removed afterwards.
- No pictures committed (game content).

## Reproduced

- Failed on main before the fix: twice out of two first starts.
- Steps:
  - openMX opened from Explorer.
  - The disc picker came up and a disc was picked.
  - When the picker closed, the foreground went to the terminal and stayed there.
  - The title page showed. Enter did nothing.
- Watcher log:
  - 20:10:47 the picker (a PowerShell process's window);
  - 20:10:59.027 WindowsTerminal;
  - no openmx line after that.
- A later start with the disc remembered had the keyboard at once.

## Cause

- The keyboard goes back to the terminal when the picker closes.
- The game window opened after that does not take it from the terminal.
- Not proved which Windows rule does this.

## Fix

- `player.rs` notes on Windows that the picker was used (`picked()`).
- `gpuwin.rs` then calls winit's `focus_window()` as the game's window opens.
- It runs only after a pick, so a normal start never pulls the keyboard from another window.
- Restarting the process, as on Unix, was not tried.
  - `focus_window` was enough.
  - A restart would leave a second process in the same console.

## After

- Twice out of two first starts, the game had the foreground.
  - Run 1: terminal 20:13:56.018, openmx 20:13:56.242.
  - Run 2: terminal 20:16:07.379, openmx 20:16:07.603.
  - So 0.2 s after the terminal got it.
- Enter with no click opened the main menu, both times.

## Tried that failed

- The first scripted "after" run used fixed pauses.
  - Two copies of the game were still running.
  - The keys arrived out of step and opened Edge.
- Fixed by closing both copies and waiting on the watcher log.

## Not verified

- A physical Windows PC.
- A pick typed in the terminal, rather than in the dialog.

## Code

- `crates/openmx/src/player.rs`: notes on Windows that the picker was used (`picked()`).
- `crates/openmx/src/gpuwin.rs`: calls winit's `focus_window()` as the game's window opens, after a pick only.
- No automatic test. The gate has no Windows.
