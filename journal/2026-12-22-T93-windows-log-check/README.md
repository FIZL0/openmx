# T93: run the Windows log check (F125), and B167's Windows check

## The PC

- Not a physical Windows PC. None could be reached:
  - one Linux desktop answered;
  - two other machines timed out;
  - two names did not resolve.
- Used instead: real Windows 11 (10.0.26200) in a throwaway KVM virtual machine.
  - 8 threads, 16 GB, no graphics card.
  - Run on a fast Linux desktop (AMD Ryzen AI MAX+ 395).
- So Windows drew with its Microsoft Basic Render Driver, on the CPU, DirectX 12.
- This says little about a PC with a graphics card, or about a slow PC.

## F125: the Windows log check

Player build made with `tools/build.sh windows`. All checks pass on build cd3570a.

- Opened openmx.exe from Explorer with Enter on the selected file (the same open as a double-click).
- The console said where the log is.
- First start: the disc picker, then the title page.
- The disc was remembered on later starts.
- Rode a one-lap race on sx01 (Los Angeles), 4 riders.
  - Started from the Run box with `--track sx01 --race --laps 1`, not through the menu.
  - The menu crawled on the CPU renderer.
- %APPDATA%\openmx had openmx-log.txt (25,253 bytes after the race) and openmx-log-previous.txt.
- The log had:
  - the version line;
  - the gpu adapter line (Microsoft Basic Render Driver, Cpu, Dx12);
  - `riding: sx01, riders 4 (players 1, AI 3), drawing 1280x800, vsync on, frame limit off`;
  - `slow ride:` lines, e.g. `slow ride: 1.1 fps, ms a frame: wait 865.0, submit 10.9, sim 3.1, present 2.0 at tick 22`.
- The race was ridden for 66 s. It was not finished.

## B167: the Windows check (nat01)

- nat01, 4 riders, Show FPS on, `--race-bot`, build 1dac48c.
- Not met on this machine.
  - 1.0 to 2.7 fps from 13 s to the end of the 86 s ride, on screen and in the log.
  - Before that, 0.1 fps at 11 s.
- The time is all in drawing: about 900 ms a frame waiting; sim 2 to 16 ms.
- The notice was not visible, so the player could not see it.
- The auto render scale dropped to 0.5 at about 52 s, and stayed there.
- sx01 on build cd3570a, for comparison:
  - 1.0 to 1.4 fps until about 30 s;
  - 1.9 to 4.6 fps after the scale dropped to 0.5 at about 31 s.
- The two rides are different builds and tracks. So they are not a before and after.

## Found and filed

- Found, already in the plan: B170 (the arrow keys do nothing on Windows).
- Filed:
  - B171: a race with no graphics card still runs at 1 to 3 fps (drawing time).
  - B172: after the first-start disc pick, the game window opens without keyboard focus.
  - B173: the notice's 12 s clock starts on the warm frame, so the player misses it.
- B173 was filed with `--force`. The plan's open B167 looked like the same work, but it is a different bug.

## Tried that failed

- Driving the menu by keys.
- Windows would not open a new script on the shared folder, so an existing script name was reused.

## Not verified

- A physical Windows PC.
- A real graphics card, and its driver line in the log.
- Frame rate on a slow PC with a graphics card.
- A start through RecompLauncher.
- A literal mouse double-click.
- Sound (the VM had no sound device).

## Code

- Nothing in the code changed.
- No pictures committed (game content).
