# F125: Windows writes openmx-log.txt, the same as the Mac app

Done: Windows now writes `openmx-log.txt` in `%APPDATA%\openmx`, beside `settings.txt`. The last launch's log is kept as `openmx-log-previous.txt`. Three new log lines show the GPU, the ride's setup and a slow ride.

## Goal

- Windows players can send us a log, as Mac and phone players already can.
- The log's first lines say what machine ran the game.

## What changed

- New file `crates/openmx/src/win_log.rs`: writes the log and keeps the previous launch's.
- `crates/openmx/src/mac_log.rs` now uses the same file rotation and first line from `win_log.rs`.
- First line of the log, on Windows and Mac: version, system, processor name, threads.
- New line `gpu adapter: name, type, backend, driver` when the desktop's GPU window opens (`gpuwin.rs`). It comes before the renderer is made, so a start that fails there still names the card.
- New line `riding: track, riders N (players, AI), drawing WxH, vsync, frame limit` at each ride's start, beside the video, shadows and detail lines.
- New line `slow ride: 2.8 fps, ms a frame: ground 168.7, scene 113.9, sim 58.4 ... at tick 56` when the work alone holds the ride under 20 fps for a second. It comes again every tenth slow second while the ride stays slow, so a long slow race does not fill the log. A frame limit's wait does not count. On every platform (`stages.rs`, `Stages::slow_ride`).

## Double-click on Windows

- A double-click gives `openmx.exe` a console window of its own. That counts as nobody reading the output.
- The window stays, and says in one line where the log is.
- A terminal it was typed in keeps its output. So does a pipe or a file.
- Chosen over closing the window: less change.

## Checked

- Unit tests pass: rotation over three launches, who reads the output, the first line, the slow-ride line.
- The Windows target builds with `tools/build.sh`'s flags.
- The real `openmx.exe` ran under Wine in a throwaway Debian container:
  - piped output kept, and no log made;
  - output to nowhere logged;
  - a second launch kept the first's as previous;
  - `start /wait` also logged.
- Mac target passes `cargo check`.
- Linux:
  - a windowed ride printed the adapter line;
  - a 4-player software ride at 1920x1080 printed slow-ride lines at 1.8 to 3.5 fps; with the every-tenth rule, 11 slow seconds in a row printed one;
  - a 60 fps ride printed none;
  - the sx01 race said riders 4 (players 1, AI 3).

## Not verified

- A real Windows PC: none here. So not checked:
  - the console window's look after a double-click;
  - the line for a DirectX 12 adapter;
  - a start from RecompLauncher. If that launcher reads the output through a pipe, the log is not written.
- The Mac app run itself: only type-checked.

## Known

- Older lines already print folder paths: settings, music, the disc. These hold the Windows user name.
- Nothing new was added, but a sent log shows them.
- Filed as a follow-up: B168.
