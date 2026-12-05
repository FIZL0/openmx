//! B84: a shell Steam started on a Wayland desktop opens its window on XWayland (opentennis's B787).
//!
//! Steam picks the Steam Input layout for the window it sees focused, and it only sees X11 windows: a
//! Wayland window counts as the desktop, so the controller keeps the Desktop layout (and in Big Picture
//! steers Steam itself) while the game gets nothing. The user's launch option `WAYLAND_DISPLAY=
//! %command%` did the same by hand; this makes it the default. `OPENMX_WAYLAND=1` keeps Wayland.

/// Whether a shell Steam started, on a Wayland desktop that also runs XWayland, opens its window
/// through X11. `var` reads the environment.
pub(crate) fn steam_wants_x11(var: impl Fn(&str) -> Option<String>) -> bool {
    let set = |k: &str| var(k).is_some_and(|v| !v.is_empty());
    cfg!(target_os = "linux")
        && (set("SteamGameId") || set("SteamAppId"))
        && set("DISPLAY")
        && (set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET"))
        && var("OPENMX_WAYLAND").as_deref() != Some("1")
}

/// Drops the Wayland variables when [`steam_wants_x11`], so the window opens on XWayland, where Steam
/// sees it as the game's and applies its controller layout; says so once. Call first thing in
/// `main`, before any other thread exists, and before `dev_env` (a player's build drops the
/// `OPENMX_` variables, `OPENMX_WAYLAND` among them).
pub(crate) fn x11_for_steam_input() {
    if !steam_wants_x11(|k| std::env::var(k).ok()) {
        return;
    }
    for k in ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"] {
        // SAFETY: the first thing `main` does, before the shell starts a thread.
        #[allow(unsafe_code)]
        unsafe {
            std::env::remove_var(k)
        };
    }
    eprintln!("openmx: started by Steam on Wayland: window on XWayland so Steam applies its controller layout (OPENMX_WAYLAND=1 keeps Wayland)");
}

#[cfg(test)]
mod tests {
    use super::steam_wants_x11;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn x11_only_for_steam_on_wayland_with_xwayland() {
        let steam = &[("SteamGameId", "12662664947105267712"), ("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "wayland-1")];
        assert_eq!(steam_wants_x11(env(steam)), cfg!(target_os = "linux"));
        let app = &[("SteamAppId", "0"), ("DISPLAY", ":0"), ("WAYLAND_SOCKET", "5")];
        assert_eq!(steam_wants_x11(env(app)), cfg!(target_os = "linux"));
        // not from Steam (a terminal), no XWayland, already X11, or kept on Wayland on purpose
        assert!(!steam_wants_x11(env(&[("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "wayland-1")])));
        assert!(!steam_wants_x11(env(&[("SteamGameId", "1"), ("WAYLAND_DISPLAY", "wayland-1")])));
        assert!(!steam_wants_x11(env(&[("SteamGameId", "1"), ("DISPLAY", ":0")])));
        assert!(!steam_wants_x11(env(&[("SteamGameId", "1"), ("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "")])));
        assert!(!steam_wants_x11(env(&[("SteamGameId", "1"), ("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "w"), ("OPENMX_WAYLAND", "1")])));
    }
}
