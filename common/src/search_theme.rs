//! Themes of the rust-search card: text files in %APPDATA%\WinRust\search-themes\*.txt, one `setting = value` a line.
//! `docs/examples/search-theme.txt` explains every setting, `docs/search-theme-files-design.md` why it is built this way.
//!
//! rs-launcher reads the chosen theme each time the card opens; rust-settings lists the files and picks one.
//! A line that makes no sense is skipped, so a typo can never keep the card from opening.
use std::{io, ops::RangeInclusive, path::{Path, PathBuf}};

/// The settings of one theme file. Empty: the card follows the WinRust style.
#[derive(Default, Debug, PartialEq, Clone)]
pub struct Theme(Vec<(String, String)>);

impl Theme {
    pub fn parse(text: &str) -> Theme {
        let line = |l: &str| {
            let l = l.trim_start_matches('\u{FEFF}').trim();
            let (key, value) = l.split_once('=').filter(|_| !l.starts_with('#'))?;
            Some((key.trim().to_ascii_lowercase(), value.trim().to_string())).filter(|(k, v)| !k.is_empty() && !v.is_empty())
        };
        Theme(text.lines().filter_map(line).collect())
    }
    /// The last line for `key` that `read` understands.
    fn last<'a, T>(&'a self, key: &str, read: impl Fn(&'a str) -> Option<T>) -> Option<T> {
        self.0.iter().rev().filter(|(k, _)| k == key).find_map(|(_, v)| read(v))
    }
    pub fn text(&self, key: &str) -> Option<&str> {
        self.last(key, Some)
    }
    /// `#rrggbb` or `#rgb`, the `#` may be left out, as a COLORREF (0x00bbggrr).
    pub fn color(&self, key: &str) -> Option<u32> {
        self.last(key, |v| {
            let v = v.strip_prefix('#').unwrap_or(v);
            let n = u32::from_str_radix(v, 16).ok().filter(|_| v.bytes().all(|b| b.is_ascii_hexdigit()))?;
            let (r, g, b) = match v.len() {
                6 => (n >> 16, n >> 8 & 255, n & 255),
                3 => ((n >> 8) * 17, (n >> 4 & 15) * 17, (n & 15) * 17),
                _ => return None,
            };
            Some(r | g << 8 | b << 16)
        })
    }
    /// A whole number; one outside `range` is skipped.
    pub fn number(&self, key: &str, range: RangeInclusive<i32>) -> Option<i32> {
        self.last(key, |v| v.parse().ok().filter(|n| range.contains(n)))
    }
    /// `on` or `off` (also yes / no, true / false, 1 / 0).
    pub fn on(&self, key: &str) -> Option<bool> {
        self.last(key, |v| match v.to_ascii_lowercase().as_str() {
            "on" | "yes" | "true" | "1" => Some(true),
            "off" | "no" | "false" | "0" => Some(false),
            _ => None,
        })
    }
}

fn base() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("WinRust"))
}

/// The themes the user can pick: the file names without `.txt`, sorted.
pub fn names() -> Vec<String> {
    base().map(|b| names_in(&b)).unwrap_or_default()
}

/// The picked theme. None: the WinRust style, also when the file is gone.
pub fn chosen() -> Option<String> {
    chosen_in(&base()?)
}

/// Picks a theme by its name in `names()`; None goes back to the WinRust style. Call `style::broadcast()` after it.
pub fn choose(name: Option<&str>) -> io::Result<()> {
    choose_in(&base().ok_or(io::ErrorKind::NotFound)?, name)
}

/// The picked theme, read from its file.
pub fn load() -> Theme {
    base().map(|b| load_in(&b)).unwrap_or_default()
}

fn names_in(base: &Path) -> Vec<String> {
    let files = std::fs::read_dir(base.join("search-themes")).into_iter().flatten().flatten().map(|e| e.path());
    let mut names: Vec<String> = files.filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt"))).filter_map(|p| Some(p.file_stem()?.to_str()?.to_string())).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

fn chosen_in(base: &Path) -> Option<String> {
    let name = std::fs::read_to_string(base.join("search-theme.txt")).ok()?;
    names_in(base).into_iter().find(|n| *n == name.trim()) // only a listed file: the name cannot lead out of the folder
}

fn choose_in(base: &Path, name: Option<&str>) -> io::Result<()> {
    let file = base.join("search-theme.txt");
    match name {
        Some(n) => std::fs::write(file, n),
        None => std::fs::remove_file(file).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    }
}

fn load_in(base: &Path) -> Theme {
    let text = chosen_in(base).and_then(|n| std::fs::read_to_string(base.join("search-themes").join(n + ".txt")).ok());
    Theme::parse(&text.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_read_and_bad_lines_skipped() {
        let t = Theme::parse("\u{FEFF}# my theme\nBackground = #242424\ntitle=bbb\nwidth = 400\nfont = Ubuntu Mono\nshow_clock = On\n#width = 500\nnonsense\n = 3\naccent =\n");
        assert_eq!((t.color("background"), t.color("title")), (Some(0x242424), Some(0xbbbbbb)));
        assert_eq!((t.number("width", 320..=1600), t.text("font"), t.on("show_clock")), (Some(400), Some("Ubuntu Mono"), Some(true)));
        assert_eq!((t.color("accent"), t.0.len()), (None, 5));
        assert_eq!(Theme::parse("a = #ffc3df").color("a"), Some(0xdfc3ff), "a COLORREF is blue, green, red");
    }

    #[test]
    fn a_value_that_makes_no_sense_leaves_the_earlier_one() {
        let t = Theme::parse("width = 400\nwidth = 9000\nwidth = wide\ntitle = #bbb\ntitle = #bbbb\ntitle = pink\ntitle = +12345\nshow_clock = on\nshow_clock = maybe");
        assert_eq!((t.number("width", 320..=1600), t.color("title"), t.on("show_clock")), (Some(400), Some(0xbbbbbb), Some(true)));
        assert_eq!(t.number("title", 0..=9), None);
    }

    #[test]
    fn only_a_listed_theme_can_be_chosen() {
        let base = std::env::temp_dir().join(format!("winrust-search-theme-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("search-themes").join("folder.txt")).unwrap();
        assert_eq!((names_in(&base), load_in(&base)), (vec![], Theme::default()));
        for (file, text) in [(r"search-themes\Beta.txt", "width = 500"), (r"search-themes\alpha.TXT", "width = 400"), (r"search-themes\notes.md", ""), ("outside.txt", "width = 900")] {
            std::fs::write(base.join(file), text).unwrap();
        }
        assert_eq!(names_in(&base), ["alpha", "Beta"]);
        choose_in(&base, Some("Beta")).unwrap();
        assert_eq!((chosen_in(&base).as_deref(), load_in(&base).text("width")), (Some("Beta"), Some("500")));
        choose_in(&base, Some(r"..\outside")).unwrap();
        assert_eq!((chosen_in(&base), load_in(&base)), (None, Theme::default()));
        choose_in(&base, None).unwrap();
        choose_in(&base, None).unwrap(); // already off
        assert_eq!(chosen_in(&base), None);
        std::fs::remove_dir_all(&base).unwrap();
    }
}
