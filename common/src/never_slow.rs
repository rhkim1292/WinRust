//! Programs the user never wants slowed, on top of the built-in `eco::KEEP`: `%APPDATA%\WinRust\never-slow.txt`, one exe name
//! per line. rust-settings (Power & storage) writes it; topbar's `eco` and `calm` read it on every tick while one of them is on,
//! so a change needs no restart.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"WinRust\never-slow.txt"))
}

/// `C:\Apps\Foo.exe` or `foo.exe` -> `foo.exe`, the way `eco::processes` names programs. None: not a program.
pub fn exe_name(path: &str) -> Option<String> {
    let name = path.trim().trim_matches('"').rsplit(['\\', '/']).next()?.trim().to_lowercase();
    (name.len() > ".exe".len() && name.ends_with(".exe")).then_some(name)
}

/// Sorted, each program once; lines that name no program are skipped.
fn parse(text: &str) -> Vec<String> {
    let mut list: Vec<String> = text.trim_start_matches('\u{feff}').lines().filter_map(exe_name).collect();
    list.sort();
    list.dedup();
    list
}

/// No file is an empty list; a file that cannot be read is an error, so that `set_in` never overwrites it.
fn read(f: &Path) -> io::Result<Vec<String>> {
    match fs::read_to_string(f) {
        Ok(t) => Ok(parse(&t)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e),
    }
}

fn set_in(f: &Path, name: &str, on: bool) -> io::Result<()> {
    let mut list = read(f)?;
    list.retain(|n| n != name);
    if on {
        list.push(name.to_string());
        list.sort();
    }
    if let Some(dir) = f.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(f, list.iter().map(|n| format!("{n}\r\n")).collect::<String>())
}

/// The user's own programs.
pub fn list() -> Vec<String> {
    file().and_then(|f| read(&f).ok()).unwrap_or_default()
}

/// Never slowed already: built in, or added by the user. `name` as `exe_name` returns it.
pub fn protected(name: &str) -> bool {
    crate::eco::KEEP.contains(&name) || list().iter().any(|n| n == name)
}

/// Adds a program to the user's list or takes it out. `name` as `exe_name` returns it.
pub fn set(name: &str, on: bool) -> io::Result<()> {
    set_in(&file().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA"))?, name, on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_those_of_the_process_list() {
        assert_eq!(exe_name(r"C:\Apps\RustCord.exe").as_deref(), Some("rustcord.exe"));
        assert_eq!(exe_name("\"C:/My Apps/Foo Bar.EXE\" ").as_deref(), Some("foo bar.exe"));
        for no in ["", "  ", ".exe", r"C:\Apps\", r"C:\Apps\notes.txt", "rustcord"] {
            assert_eq!(exe_name(no), None, "{no}");
        }
    }

    #[test]
    fn a_file_edited_by_hand_still_reads() {
        assert_eq!(parse("\u{feff}Zoom.exe\r\n\r\n# mine\r\nC:\\a\\alpha.exe\nzoom.exe"), ["alpha.exe", "zoom.exe"]);
        assert!(parse("").is_empty());
    }

    #[test]
    fn adds_once_and_removes_only_the_named_one() {
        let dir = std::env::temp_dir().join(format!("winrust-never-slow-{}", std::process::id()));
        let f = dir.join(r"WinRust\never-slow.txt");
        assert!(read(&f).unwrap().is_empty(), "no file yet");
        for n in ["b.exe", "a.exe", "b.exe"] {
            set_in(&f, n, true).unwrap();
        }
        assert_eq!(read(&f).unwrap(), ["a.exe", "b.exe"]);
        set_in(&f, "b.exe", false).unwrap();
        set_in(&f, "not-there.exe", false).unwrap();
        assert_eq!(read(&f).unwrap(), ["a.exe"]);
        fs::write(&f, [0xFF, 0xFE, 0x00]).unwrap(); // not UTF-8
        assert!(set_in(&f, "c.exe", true).is_err(), "an unreadable list is not replaced");
        assert_eq!(fs::read(&f).unwrap(), [0xFF, 0xFE, 0x00]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
