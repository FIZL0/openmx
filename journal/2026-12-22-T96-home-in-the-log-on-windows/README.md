# T96: the log on Windows shows %APPDATA% and ~, not the user folder

Done: check B168 passes on real Windows (a virtual machine, not a physical PC). No log shows the user folder. No code changed.

## Where

- Windows Server 2025 evaluation VM, build 10.0.26100, on another of our machines.
- User folder `C:\Users\<user>`, with a logged-in desktop. `<user>` is the VM's own account, `runner`, nobody's name.
- Real Windows, not Wine. A VM, not a physical PC.
- No graphics card: Microsoft Basic Render Driver through DirectX 12.
- Build: `tools/build.sh windows` at 1e99273 (v0.33.0 player build). Needs `~/.cargo/bin` first on PATH.
- Exe and disc in `C:\Users\<user>\t96\Games`.
- A broken trick pack, machine pack and texture pack in `%APPDATA%\openmx\mods`, so lines naming a pack print.

## Starts

- `starts.cmd` in this folder runs starts 2 to 7. Scheduled tasks in the logged-in session gave the desktop starts a console, as a double-click has.
- 1: disc passed as an argument, as a drop on the exe does.
- 2: `openmx.exe` opened through Explorer, as a double-click. Also checks `openmx-log-previous.txt`.
- 3: menu photo, headless.
- 4: headless ride on free09.
- 5: a tape that is missing.
- 6: a missing disc typed as `c:/users/<USER>/t96/Games/gone.iso` (other case and slashes).
- 7: `--where`.
- 8: the menu photo again, on the desktop.

## Result

- No log has `C:\Users\<user>`, or any `users` or user-name text: `starts.cmd` searched the whole logs of starts 1 to 6, and the same search ran on start 8's.
- `~` was seen only in the two error lines (starts 5 and 6). The ride (start 4) printed no path at all, and no log named the broken texture pack.
- Settings, music, Hall of Fame, trick pack, machine pack and photo lines show `%APPDATA%\openmx...`.
- Missing tape shows `~\t96\Games\no.tape`.
- Missing disc shows `~/t96/Games/gone.iso`.
- `--where` still prints whole paths, as B168 intends.
- `lines-with-paths.txt` is cut down to the lines that show a path, each log's first line and the GPU line; the build machine's name in the panic line is masked. The photo line from start 8 is not in that file: `photo: Photo saved: %APPDATA%\openmx\photos\photo-0001.png (1280x800, sim tick 0)`

## Failed first

- Start 3 ran from an ssh session. Windows gives ssh no desktop, so the GPU window could not open ("Invalid surface") and it panicked.
- Not a player's case.
- Start 8, on the desktop, worked.

## Found

- The panic text names the machine that built the exe: `/home/<builder>/.cargo/registry/...`.
- The released v0.33.0 Windows exe has that home folder about 3,200 times. It is the builder's name, not the player's.
- Filed as a follow-up: B174.

## Put back

- Tasks, exe, disc and openMX's data folder removed.
- VM switched off as it was found.

## Not verified

- A physical Windows PC with a graphics card. The code that shortens paths does not touch the card.
- A user name with a space or non-English letters.
- A Windows short name (`<NAME>~1`). B168 already lists it as not recognised.
