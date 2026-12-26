//! The floating dock on the other monitors: a centred, rounded pill, as the main bar's. (Oxid has its own: dock.rs.)

use super::*;
use super::layout::{BTN_GAP, BTN_W, right, shown};
use super::monitors::height;
use windows_sys::Win32::Graphics::Gdi::HMONITOR;

pub(super) fn on() -> bool {
    crate::dock() && !crate::mac_dock()
}

/// Windows reach under the pill, as under the main one, unless "Windows stop above the floating dock" is on.
pub(super) fn over_windows() -> bool {
    on() && crate::opt(crate::Opt::DockSpace) == 0
}

/// Where the bar of monitor `m` stands when it is a dock of either kind, None for a plain strip. Call per-monitor aware and
/// at that monitor's scale.
pub(super) unsafe fn place(m: [i32; 4], mon: HMONITOR) -> Option<[i32; 4]> {
    if crate::mac_dock() {
        return Some(dock::place_of(m, crate::mon_id(mon)));
    }
    if !on() {
        return None;
    }
    // as the main bar (`bar_x_w`): three fifths of the screen, or as wide as its contents when those set the width
    let natural = crate::fit::keep_natural_widths(crate::opt(crate::Opt::FitContent) != 0, crate::floating_bar());
    let content = natural.then(|| bars().into_iter().find(|b| b.1 == m).map(|(w, _)| content_w(w))).flatten();
    let cx = m[2] - m[0];
    let w = crate::fit::dock_width(cx, (cx * 3 / 5).max(sc(720)), content, sc(720), sc(240));
    Some(rect_in(m, w, height(), crate::dock_gap()))
}

/// A pill `w` by `h` px in the middle of the bottom edge of monitor `m`, `gap` above it.
fn rect_in(m: [i32; 4], w: i32, h: i32, gap: i32) -> [i32; 4] {
    let x = m[0] + crate::fit::centered_x(m[2] - m[0], w);
    [x, m[3] - gap - h, x + w, m[3] - gap]
}

/// The width the bar `hwnd` needs for its buttons at their natural size and its right group.
unsafe fn content_w(hwnd: HWND) -> i32 {
    let list = shown(hwnd);
    let labels = crate::uncombine() || crate::win7();
    let own = crate::opt(crate::Opt::OwnMonitor) != 0;
    let labeled = if labels {
        BTNS.with_borrow(|btns| list.iter().filter(|&&i| i > 0 && btns.get(i).is_some_and(|b| !(own && b.mon == 0) && !b.wins.is_empty())).count())
    } else {
        0
    };
    let (_, icon_slot, label_max) = bar_button_limits();
    let compact = crate::fit::compact_reserve(labels, icon_slot, sc(BTN_W + crate::spacing_delta()));
    let gap = sc(BTN_GAP);
    crate::fit::content_width((list.len() - labeled) as i32, labeled as i32, gap, compact, label_max, gap, right(hwnd).0.width() + gap)
}

/// Rounds the window of the bar `hwnd`, `b` on screen, as the main bar is rounded. Oxid cuts its own corners.
pub(super) unsafe fn shape(hwnd: HWND, b: [i32; 4]) {
    if !crate::mac() {
        crate::round_bar(hwnd, b[2] - b[0]);
    }
}

/// The buttons or the clock changed the width the pill needs: moves the window to `b`.
pub(super) unsafe fn follow(hwnd: HWND, b: [i32; 4]) {
    let mut now: RECT = zeroed();
    if on() && GetWindowRect(hwnd, &mut now) != 0 && [now.left, now.top, now.right, now.bottom] != b {
        SetWindowPos(hwnd, null_mut(), b[0], b[1], b[2] - b[0], b[3] - b[1], SWP_NOZORDER | SWP_NOACTIVATE);
        shape(hwnd, b);
        InvalidateRect(hwnd, null(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::rect_in;

    #[test]
    fn the_pill_stands_in_the_middle_above_the_bottom_edge() {
        // a monitor left of the primary, so negative coordinates
        assert_eq!(rect_in([-2048, 0, 0, 1152], 1228, 40, 8), [-1638, 1104, -410, 1144]);
    }
}
