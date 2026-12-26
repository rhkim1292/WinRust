//! Every colour and size of the search card: the WinRust style, changed by the user's theme file
//! (`common/src/search_theme.rs`, settings explained in `docs/examples/search-theme.txt`).
//! The mod and app store windows of this program keep the WinRust style: they use the `c_*` colours of state.rs.
use crate::*;
use std::rc::Rc;
use winrust_common::search_theme::{self, Theme};

pub(crate) const FOOT_H: i32 = 34;
/// The delete panel needs this much to show what it deletes; a narrower card widens while it is open.
pub(crate) const PANEL_W: i32 = 680;

/// Windows 11 rounds the window itself and knows only these three shapes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Corners { Square, Small, Round }

/// Sizes are logical pixels, multiplied by the screen scale when used.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) bg: Rgb,
    pub(crate) outline: Rgb, // around the card
    pub(crate) border: Rgb,  // around the menu, and Windows' own line around the card
    pub(crate) divider: Rgb,
    pub(crate) accent: Rgb,
    pub(crate) text: Rgb,
    pub(crate) dim: Rgb,
    pub(crate) hint: Rgb,
    pub(crate) input: Rgb,
    pub(crate) caret: Rgb,
    pub(crate) marked: Rgb, // behind selected text in the input
    pub(crate) placeholder: Rgb,
    pub(crate) title: [Rgb; 2], // of a row, of the selected row
    pub(crate) subtitle: [Rgb; 2],
    pub(crate) glyph: [Rgb; 2],
    pub(crate) selected: Rgb,
    pub(crate) clock: Rgb,
    pub(crate) scrollbar: Rgb,
    pub(crate) menu_bg: Rgb,
    pub(crate) menu_hot: Rgb,

    pub(crate) width: i32,
    pub(crate) input_h: i32,
    pub(crate) input_left: i32,
    pub(crate) input_right: i32,
    pub(crate) rows_gap: i32, // between the input and the rows
    pub(crate) rows_bottom: i32,
    pub(crate) row_h: i32,
    pub(crate) row_left: i32,
    pub(crate) row_right: i32,
    pub(crate) row_gap: i32, // between the highlights of two rows
    pub(crate) row_radius: i32,
    pub(crate) icon: i32,
    pub(crate) icon_left: i32,
    pub(crate) text_left: i32,
    pub(crate) max_rows: usize,
    pub(crate) corners: Corners,
    pub(crate) opacity: i32, // percent
    pub(crate) light: bool,

    pub(crate) font: String,
    pub(crate) input_size: i32,
    pub(crate) title_size: i32,
    pub(crate) title_weight: i32,
    pub(crate) subtitle_size: i32,
    pub(crate) glyph_size: i32,

    pub(crate) show_border: bool,
    pub(crate) show_magnifier: bool,
    pub(crate) show_divider: bool,
    pub(crate) show_marker: bool, // the accent bar on the selected row
    pub(crate) show_hints: bool,
    pub(crate) show_recent: bool,
    pub(crate) show_scrollbar: bool,
    pub(crate) show_clock: bool,
    pub(crate) clock_format: Option<String>,
    pub(crate) placeholder_text: Option<String>,
}

impl Look {
    pub(crate) fn of(t: &Theme) -> Look {
        let p = pal();
        let color = |key: &str, default: u32| t.color(key).unwrap_or(default);
        let num = |key: &str, default: i32, min: i32, max: i32| t.number(key, min..=max).unwrap_or(default);
        let on = |key: &str, default: bool| t.on(key).unwrap_or(default);
        let (bg, line, accent, text, dim) = (color("background", p.bg), color("border", p.line), color("accent", p.accent), color("text", p.text), color("dim", p.dim));
        let light = if t.color("background").is_some() { luma(bg) > 127 } else { style().light() };
        let (faint, selected) = (mixc(dim, bg, 0.4), color("selected", p.active));
        let pair = |key: &str, default: u32| {
            let normal = color(key, default);
            [cr(normal), cr(color(&format!("selected_{key}"), normal))]
        };
        let show_magnifier = on("show_magnifier", true);
        Look {
            bg: cr(bg),
            outline: cr(color("border", mixc(bg, text, if light { 0.31 } else { 0.37 }))),
            border: cr(line),
            divider: cr(color("divider", line)),
            accent: cr(accent),
            text: cr(text),
            dim: cr(dim),
            hint: cr(color("hint", faint)),
            input: cr(color("input", text)),
            caret: cr(color("caret", accent)),
            marked: cr(mixc(bg, accent, 0.36)),
            placeholder: cr(color("placeholder", faint)),
            title: pair("title", text),
            subtitle: pair("subtitle", dim),
            glyph: pair("glyph", accent),
            selected: cr(selected),
            clock: cr(color("clock", dim)),
            scrollbar: cr(color("scrollbar", faint)),
            menu_bg: cr(color("menu", mixc(bg, line, 0.5))),
            menu_hot: cr(color("menu_selected", selected)),

            width: num("width", 680, 320, 1600),
            input_h: num("input_height", 64, 28, 160),
            input_left: num("input_left", if show_magnifier { 58 } else { 22 }, 0, 200),
            input_right: num("input_right", 24, 0, 200),
            rows_gap: num("rows_gap", 8, 0, 60),
            rows_bottom: num("rows_bottom", 8, 0, 60),
            row_h: num("row_height", 52, 28, 160),
            row_left: num("row_left", 8, 0, 60),
            row_right: num("row_right", 8, 0, 60),
            row_gap: num("row_gap", 4, 0, 20),
            row_radius: num("row_radius", 10, 0, 40),
            icon: num("icon_size", 28, 12, 96),
            icon_left: num("icon_left", 24, 0, 200),
            text_left: num("text_left", 66, 0, 250),
            max_rows: num("max_results", 7, 1, 15) as usize,
            corners: match t.text("corners").map(str::to_ascii_lowercase).as_deref() {
                Some("square") => Corners::Square,
                Some("small") => Corners::Small,
                Some("round") => Corners::Round,
                _ if style().square() => Corners::Square,
                _ => Corners::Round,
            },
            opacity: num("opacity", 100, 30, 100),
            light,

            font: t.text("font").unwrap_or(ui_face()).to_string(),
            input_size: num("input_size", 22, 9, 60),
            title_size: num("title_size", 16, 9, 40),
            title_weight: num("title_weight", 600, 100, 900),
            subtitle_size: num("subtitle_size", 13, 9, 40),
            glyph_size: num("glyph_size", 20, 9, 60),

            show_border: on("show_border", true),
            show_magnifier,
            show_divider: on("show_divider", true),
            show_marker: on("show_marker", true),
            show_hints: on("show_key_hints", true),
            show_recent: on("show_recent", true),
            show_scrollbar: on("show_scrollbar", false),
            show_clock: on("show_clock", false),
            clock_format: t.text("clock_format").map(String::from),
            placeholder_text: t.text("placeholder_text").map(String::from),
        }
    }
    /// From the top of the input to the first row.
    pub(crate) fn rows_top(&self) -> i32 {
        self.input_h + self.rows_gap
    }
    /// Top of a row's title, where its folder starts, and where that ends.
    pub(crate) fn lines(&self) -> (i32, i32, i32) {
        let (title, sub) = (self.title_size + 6, self.subtitle_size + 5);
        let top = (self.row_h - title - sub + 2) / 2;
        (top, top + title, top + title + sub)
    }
    /// The radius the card draws its own corners with.
    pub(crate) fn radius(&self) -> i32 {
        if self.corners == Corners::Small { 5 } else { 14 }
    }
    /// The radius of a shape on the card: none at all when the card is square.
    pub(crate) fn round(&self, r: f32) -> f32 {
        if self.corners == Corners::Square { 0.5 } else { r.max(0.5) } // a hair of a radius: zero-size arcs would drop the whole shape
    }
}

fn luma(c: u32) -> u32 {
    ((c & 255) * 299 + (c >> 8 & 255) * 587 + (c >> 16 & 255) * 114) / 1000
}

thread_local!(static LOOK: RefCell<Rc<Look>> = RefCell::new(Rc::new(Look::of(&Theme::default()))));

pub(crate) fn look() -> Rc<Look> {
    LOOK.with_borrow(Rc::clone)
}

/// Takes a new look; true when it differs from the one before.
pub(crate) fn set_look(new: Look) -> bool {
    LOOK.with_borrow_mut(|l| {
        let changed = **l != new;
        *l = Rc::new(new);
        changed
    })
}

/// Reads the WinRust style and the theme file again.
pub(crate) fn reload_look() -> bool {
    set_look(Look::of(&search_theme::load()))
}

/// The width of the card right now, logical pixels.
pub(crate) fn card_w(s: &St) -> i32 {
    let w = look().width;
    if s.purge.is_some() { w.max(PANEL_W) } else { w }
}

/// Left edge and width of the window. `s.x` is for the usual width; a wider card grows to both sides.
pub(crate) fn span(s: &St) -> (i32, i32) {
    let px = |w: i32| (w as f32 * s.scale) as i32;
    let w = px(card_w(s));
    (s.x - (w - px(look().width)) / 2, w)
}

/// Windows 11: rounded corners (square in the terminal and tiling styles), dark frame, border colour. False on Windows 10,
/// which rejects the corner attribute.
pub(crate) unsafe fn frame(h: HWND, border: Option<Rgb>) -> bool {
    let k = look();
    let round = match k.corners { Corners::Square => 1i32, Corners::Round => 2, Corners::Small => 3 };
    let (dark, border) = (!k.light as i32, border.map_or(-2, |c| rgb(c) as i32)); // -2: DWMWA_COLOR_NONE
    let hr = DwmSetWindowAttribute(h, 33, &round as *const _ as _, 4);
    DwmSetWindowAttribute(h, 20, &dark as *const _ as _, 4);
    DwmSetWindowAttribute(h, 34, &border as *const _ as _, 4);
    hr == 0
}

/// The window's opacity while it fades (`alpha` 0 to 1).
pub(crate) fn opacity(alpha: f32) -> u8 {
    (alpha * 255.0 * look().opacity as f32 / 100.0).round() as u8
}

/// The files opened most recently, unless the theme hides them.
pub(crate) fn recent_rows() -> Vec<String> {
    if look().show_recent { recent::paths() } else { vec![] }
}

/// The time in the theme's format ("hh:mm tt"), or Windows' own short time.
pub(crate) fn clock_text(format: Option<&str>) -> String {
    use windows_sys::Win32::Globalization::{GetTimeFormatEx, TIME_NOSECONDS};
    let (format, mut out) = (format.map(wide), [0u16; 80]);
    let (flags, picture) = format.as_ref().map_or((TIME_NOSECONDS, null()), |f| (0, f.as_ptr()));
    let n = unsafe { GetTimeFormatEx(null(), flags, null(), picture, out.as_mut_ptr(), out.len() as i32) };
    String::from_utf16_lossy(&out[..(n.max(1) - 1) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_theme_the_card_keeps_its_sizes() {
        let k = Look::of(&Theme::default());
        assert_eq!((k.width, k.input_h, k.rows_top(), k.row_h, k.max_rows, k.lines()), (680, 64, 72, 52, 7, (7, 29, 47)));
        assert_eq!((k.bg, k.text, k.opacity, k.show_hints, k.show_clock), (c_bg(), c_text(), 100, true, false));
        set_look(k);
        assert_eq!((opacity(1.0), opacity(0.0)), (255, 0));
    }

    #[test]
    fn a_theme_changes_only_what_it_names() {
        let k = Look::of(&Theme::parse("background = #ffffff\ntitle = #bbb\nselected_title = #fff\nsubtitle = #777\nshow_magnifier = off\nmax_results = 0\ncorners = small"));
        assert_eq!((k.bg, k.light, k.title, k.subtitle), ((255, 255, 255), true, [(0xbb, 0xbb, 0xbb), (255, 255, 255)], [(0x77, 0x77, 0x77); 2]));
        assert_eq!((k.input_left, k.max_rows, k.corners, k.accent), (22, 7, Corners::Small, c_accent()));
    }

    #[test]
    fn a_small_card_is_only_its_input_until_something_is_typed_and_widens_for_the_delete_panel() {
        set_look(Look::of(&Theme::parse("width = 400\ninput_height = 42\nrow_height = 58\nrows_gap = 0\nmax_results = 2\nshow_recent = off\nshow_key_hints = off")));
        let mut s = St { scale: 1.0, x: 500, ..St::default() };
        s.edit.history = vec!["report".into()];
        assert_eq!((recent_rows().len(), target_height(&s), span(&s)), (0, 42.0, (500, 400)));
        s.results = vec![r"C:\a.txt".into(); 5];
        assert_eq!(target_height(&s), (42 + 2 * 58 + 8) as f32);
        st(|x| *x = s);
        assert_eq!([41, 42, 99, 100, 157, 158].map(row_at), [None, Some(0), Some(0), Some(1), Some(1), None], "the mouse finds the rows where they are drawn");
        move_sel(2);
        assert_eq!(st(|s| (s.sel, s.top)), (2, 1), "two rows show at once");
        assert_eq!(st(|s| { s.purge = Some(Purge::Scanning(r"C:\a.txt".into())); span(s) }), (360, 680));
        st(|s| *s = St::default());
        set_look(Look::of(&Theme::default()));
    }

    #[test]
    fn the_shipped_example_is_the_normal_card() {
        let example = include_str!("../../../../../docs/examples/search-theme.txt");
        assert_eq!(Theme::parse(example), Theme::default(), "every setting of the example is commented out");
        // "# words" is a comment, "#width = 680" a setting to switch on
        let on: Vec<&str> = example.lines().filter_map(|l| l.strip_prefix('#')).filter(|l| !l.is_empty() && !l.starts_with(' ')).collect();
        let sizes = |k: Look| (k.width, k.lines(), k.icon_left, k.text_left, k.input_left, k.input_right, k.rows_top(), k.rows_bottom, k.row_gap, k.row_radius, k.max_rows, k.opacity);
        assert_eq!(sizes(Look::of(&Theme::parse(&on.join("\n")))), sizes(Look::of(&Theme::default())), "the example names the normal values");

        let explained: std::collections::BTreeSet<&str> = on.iter().filter_map(|l| Some(l.split_once(' ')?.0)).filter(|k| !k.starts_with("selected_")).collect();
        let source = include_str!("look.rs").split("#[cfg(test)]").next().unwrap();
        let read = source.split("(\"").skip(1).filter_map(|s| s.split('"').next()).filter(|k| k.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') && !["square", "small", "round"].contains(k)).collect();
        assert_eq!(explained, read, "the example explains exactly the settings that are read");
    }

    #[test]
    fn the_clock_follows_the_format() {
        assert_eq!(clock_text(Some("'at' HH")).len(), 5);
        assert!(clock_text(None).contains(|c: char| c.is_ascii_digit()));
    }
}
