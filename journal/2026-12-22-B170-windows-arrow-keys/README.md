# B170: the arrow keys work on Windows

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

- Failed on main before the fix.
- On the main menu:
  - Down held for 2.5 s left Free Ride selected.
  - K held for 0.6 s moved the selection to Race.

## Cause

- `gpuwin.rs` used winit's `to_scancode()` plus 8 as the key's number.
- winit's scancodes are each platform's own numbers.
- Windows' arrows are 0xE048 and so on. These are outside the 256-entry table, so they were dropped.
- The same happened to:
  - Home, End, Page Up, Page Down, Insert, Delete;
  - right Ctrl and right Alt;
  - numpad Enter and numpad /.
- Right Shift was right already (0x36).
- Read in `third_party/winit`: the Mac's scancodes are another numbering again.
  - So the Mac build's keys were very likely wrong as well.
  - Not checked on a Mac.

## Fix

- New file `crates/openmx/src/key_codes.rs`.
  - It maps winit's `KeyCode` names to the shell's numbers (`window::key`, X keycodes).
  - It works on every desktop.
- `crates/openmx/src/gpuwin.rs` uses it.

## After

- Same VM.
- Down moved Free Ride to Race.
- Down again moved it to Local Game.
- Up moved it back to Race.

## Tests

- Two unit tests in `key_codes.rs`:
  - arrows, both Shifts and others give `window::key`'s codes;
  - on Linux, every key up to Delete keeps the number it had (scancode + 8).
- These could not fail on the old code on Linux, because Linux's scancodes were right.
- The VM is the check that failed before.

## Changed on purpose

- A key winit has no name for is now ignored on Linux too.
- No binding could name one.

## Not verified

- A physical Windows PC.
- A Mac.
- Not pressed in the VM: Left and Right, Home, End, Delete, right Ctrl and Alt, right Shift.
  - Left, Right and right Shift are held by the unit test.
  - The others are held by the scancode test on Linux.
