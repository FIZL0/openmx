//! The Windows build's log (F125), as the Mac app's (`mac_log.rs`) and the phones': a launch nobody reads the output
//! of writes it to [`LOG`] in the data folder beside settings.txt, the launch before's kept as [`PREVIOUS`] (reopening
//! after a crash would otherwise overwrite the crash's log). openmx.exe is a console program, so Windows opens a
//! console window of its own for a double-click or a launcher's start: that one counts as nobody reading, and is told
//! where the output went. A terminal the shell was typed in, a pipe or a file keeps its output.
//!
//! The file's turn ([`turned`]) is the Mac's too, as is its first line ([`machine_line`]).

use std::fs::File;
use std::path::Path;

/// The log, in the data folder.
pub const LOG: &str = "openmx-log.txt";
/// The launch before's.
pub const PREVIOUS: &str = "openmx-log-previous.txt";

/// A new, empty [`LOG`] in `dir` (made if missing), the one there kept as [`PREVIOUS`]. `None` where it can't be made.
pub fn turned(dir: &Path) -> Option<File> {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join(LOG);
    let _ = std::fs::rename(&path, dir.join(PREVIOUS));
    File::create(&path).ok()
}

/// What stdout or stderr goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Out {
    /// A file or a pipe: somebody asked for the output.
    Kept,
    /// A console window.
    Console,
    /// No handle, or NUL.
    Nowhere,
}

/// Whether somebody reads the output: it goes to a file or a pipe, or to a console other programs are on too (the
/// terminal the shell was typed in). `on_console` is how many programs are on ours.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn read(outs: [Out; 2], on_console: u32) -> bool {
    outs.contains(&Out::Kept) || (outs.contains(&Out::Console) && on_console > 1)
}

/// stdout and stderr into [`LOG`] in `dir` when nobody reads them. Call before the shell's threads start.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn unwatched_to(dir: &Path) {
    use std::os::windows::io::IntoRawHandle;
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_DISK, FILE_TYPE_PIPE, GetFileType};
    use windows_sys::Win32::System::Console::{
        GetConsoleMode, GetConsoleProcessList, GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
    };
    let out = |which| {
        // SAFETY: reads of this process's own standard handle, checked before it is asked about
        unsafe {
            let handle = GetStdHandle(which);
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                return Out::Nowhere;
            }
            let mut mode = 0;
            match GetFileType(handle) {
                FILE_TYPE_DISK | FILE_TYPE_PIPE => Out::Kept,
                _ if GetConsoleMode(handle, &mut mode) != 0 => Out::Console,
                _ => Out::Nowhere,
            }
        }
    };
    let outs = [out(STD_OUTPUT_HANDLE), out(STD_ERROR_HANDLE)];
    let mut ids = [0u32; 2];
    // SAFETY: the list is `ids`, its length handed with it; more programs than fit are only counted
    let on_console = unsafe { GetConsoleProcessList(ids.as_mut_ptr(), ids.len() as u32) };
    if read(outs, on_console) {
        return;
    }
    let Some(file) = turned(dir) else { return };
    if outs.contains(&Out::Console) {
        println!("openMX is running. Its log is {LOG}, in %APPDATA%\\openmx. Closing this window closes the game.");
    }
    let handle = file.into_raw_handle();
    // SAFETY: the open file's handle, never closed, before any thread of ours writes; std asks for the handle at
    // every write
    unsafe {
        SetStdHandle(STD_OUTPUT_HANDLE, handle);
        SetStdHandle(STD_ERROR_HANDLE, handle);
    }
    println!("{}", machine_line());
}

/// The log's first line: the build, the system and the processor.
pub fn machine_line() -> String {
    let threads = std::thread::available_parallelism().map_or(0, |n| n.get());
    format!(
        "{} on {} {}, {}, {threads} threads",
        crate::menu::VERSION_LINE,
        std::env::consts::OS,
        std::env::consts::ARCH,
        cpu().unwrap_or_else(|| "an unknown processor".into())
    )
}

/// The processor's name as it says it itself.
#[cfg(target_arch = "x86_64")]
#[allow(unsafe_code, unused_unsafe)]
fn cpu() -> Option<String> {
    use std::arch::x86_64::__cpuid;
    // SAFETY: every x86-64 processor has cpuid; the name's leaves are read only where the processor says it has them
    let leaves = unsafe {
        if __cpuid(0x8000_0000).eax < 0x8000_0004 {
            return None;
        }
        [__cpuid(0x8000_0002), __cpuid(0x8000_0003), __cpuid(0x8000_0004)]
    };
    let bytes: Vec<u8> = leaves.iter().flat_map(|l| [l.eax, l.ebx, l.ecx, l.edx]).flat_map(u32::to_le_bytes).take_while(|&b| b != 0).collect();
    let name = String::from_utf8_lossy(&bytes).split_whitespace().collect::<Vec<_>>().join(" ");
    (!name.is_empty()).then_some(name)
}

#[cfg(not(target_arch = "x86_64"))]
fn cpu() -> Option<String> {
    cfg!(target_os = "macos").then(|| "Apple Silicon".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// F125: each launch starts an empty log and keeps the one before's, and only that one.
    #[test]
    fn a_launch_keeps_the_log_before_it() {
        let dir = std::env::temp_dir().join(format!("openmx-win-log-{}", std::process::id())).join("data");
        let text = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        for launch in ["first", "second", "third"] {
            let mut log = turned(&dir).expect("a log");
            assert_eq!(text(LOG).as_deref(), Some(""), "{launch}: not a new log");
            log.write_all(launch.as_bytes()).unwrap();
            let before = match launch {
                "first" => None,
                "second" => Some("first"),
                _ => Some("second"),
            };
            assert_eq!(text(PREVIOUS).as_deref(), before);
        }
        assert_eq!(text(LOG).as_deref(), Some("third"));
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    /// F125: a terminal, a pipe and a file keep the output; a console opened for this launch alone does not.
    #[test]
    fn only_output_nobody_reads_is_logged() {
        use Out::*;
        assert!(read([Console, Console], 2), "typed in a terminal");
        assert!(read([Kept, Kept], 0), "a launcher reading both");
        assert!(read([Kept, Console], 1), "one of them to a file");
        assert!(!read([Console, Console], 1), "a double-click's own window");
        assert!(!read([Nowhere, Nowhere], 0), "no console at all");
        assert!(!read([Nowhere, Nowhere], 2), "both to NUL");
    }

    /// F125: the first line names the build and the processor.
    #[test]
    fn the_first_line_names_the_build() {
        let line = machine_line();
        assert!(line.starts_with(crate::menu::VERSION_LINE), "{line}");
        assert!(line.ends_with(" threads"), "{line}");
        #[cfg(target_arch = "x86_64")]
        assert!(!line.contains("unknown processor"), "{line}");
    }
}
