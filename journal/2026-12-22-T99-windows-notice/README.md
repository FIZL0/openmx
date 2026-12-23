# T99: the no-graphics-card notice on real Windows

## Result

- The "Running without your graphics card" notice shows for 12 s from the race's first picture on Windows 11 with the Basic Render Driver.
- No product change.

## The test PC

- Windows 11 (10.0.26200.8037) in a throwaway KVM virtual machine (docker image dockurr/windows) on this Linux desktop.
- Not a physical PC.
- 8 threads, 16 GB, no graphics card.
- Another task's similar VM (B171a) was running on the same desktop.

## Build and race

- Build: `tools/build.sh windows` at main's 1ad4817f5 (0.33.0, has B173 and B171).
- The log says: "gpu adapter: Microsoft Basic Render Driver, Cpu, Dx12".
- Race: `--track nat01 --race --race-bot --racers 4 --timings --seconds 60`, in a window.
- Started from the command line, not through the menus.
- Pictures: QEMU monitor screendump, one each second (gaps 1.00 s), 63 pictures.

## Second run (the one that counts)

- Pictures 2-13: loading.
- The warm frame took 10.7 s.
- First frame at 12.37 s after launch.
- Notice on every picture 14 to 26: 13 pictures, 12.03 s from first to last.
- Notice absent from picture 27 on.
- The race ran at about 2 to 3 fps meanwhile.
- So B173's fix holds.
- With a 10.7 s warm frame, the old clock would have left only about 1 s of notice. This is inferred; the old build was not run here.

## First run

- Same timing: the warm frame took 9.9 s; only the notice's right edge could be seen, on pictures 14 to 26, gone at 27.
- Windows' first-login Start menu covered the middle, so the run was repeated after closing it with Esc.

## Seen

- While loading, the window is a plain white block with black at the right and bottom.
- The loading screen is drawn by the menus' front end. A `--track` start does not have that front end.
- Not looked at through the menus.

## Where

- Scripts: `research/windows-notice/`.
  - `oem/install.bat` and `oem/agent.bat` go in the container's /oem.
  - `race.cmd` is dropped in the shared folder as `job.cmd`.
  - `shots.sh` runs inside the container before it.
  - The container needs `ARGUMENTS="-monitor unix:/run/t99-monitor.sock,server=on,wait=off"`.
- Pictures, contact sheet and log: `context/t99-windows-notice/` (git-ignored, game content).

## Tried that failed

- `tools/build.sh windows` said mingw was missing and left an older openmx.exe in dist/windows.
- Cause: Arch's rustc was ahead of rustup's on PATH. Putting `~/.cargo/bin` first fixed it.
- The old exe was deleted before rebuilding, so it was never the one tested.

## Left behind

- The VM's container is removed.
- The VM's disk folder `target/t99-vm` (23 GB, git-ignored, in slot s1's worktree) is not removed.
- A safety check refused the delete. A person has to remove it.

## Not verified

- A physical Windows PC without a working graphics driver.
- A race started through the menus on Windows.
