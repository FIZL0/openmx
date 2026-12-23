//! The home folder kept out of what the shell prints (B168): players send us openmx-log.txt, and a home folder is
//! named after its user. [`println!`] and [`eprintln!`] here take std's place in every module of the shell, so every
//! line they print, an error that names a path among them, has its home part shortened: `~`, or on Windows `%APPDATA%`
//! for the data folder's part. A panic's own message is std's and is not shortened. `--where`, asked for in a terminal,
//! prints its paths whole with `std::println!`.

use std::path::Path;
use std::sync::OnceLock;

/// std's `println!`, the home folder shortened.
macro_rules! println {
    ($($t:tt)*) => { std::println!("{}", $crate::home_path::shortened(std::format!($($t)*))) };
}
/// std's `eprintln!`, the home folder shortened.
macro_rules! eprintln {
    ($($t:tt)*) => { std::eprintln!("{}", $crate::home_path::shortened(std::format!($($t)*))) };
}

/// `text` with this process's home folder shortened wherever it stands.
pub fn shortened(text: String) -> String {
    static FOLDERS: OnceLock<Vec<(String, &'static str)>> = OnceLock::new();
    let folders = FOLDERS.get_or_init(|| folders_in(|k| std::env::var_os(k).map(|v| v.to_string_lossy().into_owned())));
    shorten(&text, folders, cfg!(windows))
}

/// The folders to shorten and what each is written as, the longest first; each also as the links in it resolve (some
/// systems' `/home` is a link to `/var/home`). `env` reads the environment.
fn folders_in(env: impl Fn(&str) -> Option<String>) -> Vec<(String, &'static str)> {
    let names: &[(&str, &str)] = if cfg!(windows) { &[("APPDATA", "%APPDATA%"), ("USERPROFILE", "~")] } else { &[("HOME", "~")] };
    let mut out = Vec::new();
    for &(name, short) in names {
        let Some(folder) = env(name) else { continue };
        let real = std::fs::canonicalize(&folder).ok().map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_string());
        for folder in [Some(folder), real].into_iter().flatten() {
            let folder = folder.trim_end_matches(['/', '\\']).to_string();
            // a home that is the root, or no whole path, would shorten every path
            if Path::new(&folder).is_absolute() && Path::new(&folder).file_name().is_some() && !out.iter().any(|(f, _)| *f == folder) {
                out.push((folder, short));
            }
        }
    }
    out.sort_by_key(|(f, _)| std::cmp::Reverse(f.len()));
    out
}

/// `text` with each of `folders` written short, where it stands as a whole folder: not `/home/pat` in `/home/patricia`
/// or in `/mnt/home/pat`. `/home/pat.old` is shortened all the same, to `~.old`: it says the name too. `windows`: letters match in either case, and `\` as `/` or as a quoted `\\`.
fn shorten(text: &str, folders: &[(String, &str)], windows: bool) -> String {
    let part = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut before = None;
    while let Some(c) = rest.chars().next() {
        let found = (!before.is_some_and(|b| part(b) || b == '.'))
            .then(|| folders.iter().find_map(|(f, short)| Some((after(rest, f, windows)?, *short))))
            .flatten()
            .filter(|(left, _)| !left.starts_with(part));
        if let Some((left, short)) = found {
            out.push_str(short);
            (rest, before) = (left, short.chars().last());
        } else {
            out.push(c);
            (rest, before) = (&rest[c.len_utf8()..], Some(c));
        }
    }
    out
}

/// What of `text` is left after `folder`, when it starts with it.
fn after<'a>(text: &'a str, folder: &str, windows: bool) -> Option<&'a str> {
    if !windows {
        return text.strip_prefix(folder);
    }
    let mut left = text;
    for f in folder.chars() {
        let c = left.chars().next()?;
        left = &left[c.len_utf8()..];
        if matches!(f, '\\' | '/') {
            if !matches!(c, '\\' | '/') {
                return None;
            }
            left = if c == '\\' { left.strip_prefix('\\').unwrap_or(left) } else { left };
        } else if !c.to_lowercase().eq(f.to_lowercase()) {
            return None;
        }
    }
    Some(left)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B168: a path under the home folder is printed without it, and only that folder is taken for it.
    #[test]
    fn a_path_under_the_home_folder_is_printed_without_it() {
        let home = [("/home/pat".to_string(), "~")];
        for (text, want) in [
            ("front end: settings in /home/pat/.local/share/openmx", "front end: settings in ~/.local/share/openmx"),
            ("/home/pat/a and /home/pat/b", "~/a and ~/b"),
            ("no mods in \"/home/pat\": /home/pat: gone", "no mods in \"~\": ~: gone"),
            ("file:///home/pat/é.iso", "file://~/é.iso"),
            ("/home/patricia/a /home/pat-2/a /mnt/home/pat/a", "/home/patricia/a /home/pat-2/a /mnt/home/pat/a"),
            ("copied to /home/pat.old/a, from /home/pat.", "copied to ~.old/a, from ~."),
            ("125sx, 60 fps", "125sx, 60 fps"),
        ] {
            assert_eq!(shorten(text, &home, false), want);
        }
    }

    /// B168: Windows' paths, whichever slash and case they come in, quoted by `{:?}` too.
    #[test]
    fn a_windows_path_is_printed_from_appdata_or_home() {
        let folders = [(r"C:\Users\Pat\AppData\Roaming".to_string(), "%APPDATA%"), (r"C:\Users\Pat".to_string(), "~")];
        for (text, want) in [
            (r"settings in C:\Users\Pat\AppData\Roaming\openmx", r"settings in %APPDATA%\openmx"),
            (r"disc: c:\users\pat\Games\MX.iso", r"disc: ~\Games\MX.iso"),
            (r#"opening "C:\\Users\\Pat\\Games""#, r#"opening "~\\Games""#),
            ("C:/Users/Pat/Games", "~/Games"),
            (r"\\?\C:\Users\Pat\Games", r"\\?\~\Games"),
            (r"C:\Users\Patricia\Games", r"C:\Users\Patricia\Games"),
        ] {
            assert_eq!(shorten(text, &folders, true), want);
        }
    }

    /// B168: a home that is the root, empty, relative or not set shortens nothing.
    #[cfg(unix)]
    #[test]
    fn a_home_that_names_nobody_is_left_alone() {
        for home in [Some("/"), Some(""), Some("pat"), None] {
            assert_eq!(folders_in(|_| home.map(String::from)), []);
        }
        assert_eq!(folders_in(|_| Some("/no-such-home/pat/".into())), [("/no-such-home/pat".to_string(), "~")]);
    }
}
