# B84: started by Steam on Wayland, the window opens on XWayland

Steam applies a game's controller layout only to X11 windows; a Wayland window counts as the desktop,
so the controller kept steering Big Picture. The user's workaround was the launch option
`WAYLAND_DISPLAY= %command%`. Now the shell does that by itself.

## What I did

- Ported opentennis B787 (commit 533fc8706; the brief names `seats/steam_window.rs`, which is not in
  opentennis's tree now: B787 put the code in `seats/steam_pads.rs`; read only) into
  `crates/openmx/src/steam_window.rs`: `steam_wants_x11` (the env predicate) and
  `x11_for_steam_input`, which removes `WAYLAND_DISPLAY` and `WAYLAND_SOCKET` and logs one line.
- Rule: Linux, `SteamGameId` or `SteamAppId` set, `DISPLAY` set, `WAYLAND_DISPLAY` or
  `WAYLAND_SOCKET` set, and `OPENMX_WAYLAND` not `1`. Empty values count as unset.
- `main.rs` calls it first thing, before `dev_env`: a player's (`ship`) build drops every `OPENMX_`
  variable there, which would lose `OPENMX_WAYLAND`.
- Unit test `x11_only_for_steam_on_wayland_with_xwayland` in the module (bin tests).

## Before / after (live, this Hyprland desktop, `live.sh` here)

`live.sh` starts the shell with the given variables, reads its client from `hyprctl clients -j`, then
stops it. Steam's start was stood in for by setting `SteamAppId=1 SteamGameId=1`.

- Before (main's code), Steam variables: `xwayland: False` — the bug.
- After, Steam variables: `xwayland: True`, log line
  `openmx: started by Steam on Wayland: window on XWayland so Steam applies its controller layout (OPENMX_WAYLAND=1 keeps Wayland)`.
- After, from a terminal (no Steam variables): `xwayland: False`.
- After, Steam variables plus `OPENMX_WAYLAND=1`: `xwayland: False`.

## Not verified

- A real launch from Steam Big Picture, and that Steam then applies the controller layout: Steam
  is not installed on this machine (`which steam` finds nothing); I only set Steam's variables by hand.

Next: launch openmx from Big Picture on a Wayland desktop without the `WAYLAND_DISPLAY=` launch option
and check `hyprctl clients -j` shows `xwayland: true` and the controller drives the game.
- A `ship` build (`OPENMX_WAYLAND` read before `dev_env` strips it): checked by reading the order in
  `main`, not by building with `--features ship`.
