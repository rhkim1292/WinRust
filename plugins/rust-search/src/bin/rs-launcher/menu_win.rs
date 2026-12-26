use crate::*;

// The right-click menu is a window of its own, so it opens at the pointer and may reach past the card. No system popup:
// that one is light-themed and its modal loop stalls the animation timers. It never takes the focus: the card would
// close without it, and the card's window procedure handles the menu's keys.

const MENU_W: i32 = 270;
const MENU_ITEM_H: i32 = 32;
const MENU_PAD: i32 = 6;

thread_local!(static WND: std::cell::Cell<HWND> = const { std::cell::Cell::new(null_mut()) });

fn menu_size(len: usize, scale: f32) -> (i32, i32) {
    let p = |v: i32| (v as f32 * scale).round() as i32;
    (p(MENU_W), p(MENU_PAD) * 2 + len as i32 * p(MENU_ITEM_H))
}

/// Top left corner of the menu: the pointer. Where the monitor ends it opens to the other side of the pointer, as Windows'
/// own menus do, so that no action comes to lie under it.
fn menu_place(at: POINT, (w, h): (i32, i32), work: &RECT) -> (i32, i32) {
    let side = |at: i32, len: i32, from: i32, to: i32| if at + len <= to { at } else { at - len }.min(to - len).max(from);
    (side(at.x, w, work.left, work.right), side(at.y, h, work.top, work.bottom))
}

/// The action at `y` of the menu's window.
fn menu_item_at(y: i32) -> Option<usize> {
    st(|s| {
        let p = |v: i32| (v as f32 * s.scale).round() as i32;
        let last = s.menu.as_ref()?.items.len().checked_sub(1)?;
        Some((((y - p(MENU_PAD)) / p(MENU_ITEM_H)).max(0) as usize).min(last))
    })
}

/// The menu's window, made on the first right click. It belongs to the card `h`, so it is always above it.
unsafe fn menu_window(h: HWND) -> HWND {
    if WND.get().is_null() {
        let (hi, cls) = (GetModuleHandleW(null()), wide("rs_launcher_menu")); // topbar finds the card by its class: not the same one
        RegisterClassW(&WNDCLASSW { style: CS_DROPSHADOW, lpfnWndProc: Some(menu_proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: cls.as_ptr(), ..zeroed() });
        WND.set(CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, cls.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, h, null_mut(), hi, null()));
    }
    WND.get()
}

/// Shows the menu the card `h` has just got.
pub(crate) unsafe fn show_menu(h: HWND) {
    let Some((at, (w, hgt), scale, alpha)) = st(|s| s.menu.as_ref().map(|m| (m.at, menu_size(m.items.len(), s.scale), s.scale, s.alpha))) else { return };
    let mw = menu_window(h);
    if mw.is_null() {
        return st(|s| s.menu = None); // no window: the keys must not go to a menu nobody sees
    }
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &mut mi);
    let (x, y) = menu_place(at, (w, hgt), &mi.rcWork);
    let k = look();
    if !frame(mw, Some(k.border)) {
        let r = if k.corners == Corners::Square { 0 } else { (20.0 * scale) as i32 };
        SetWindowRgn(mw, CreateRoundRectRgn(0, 0, w + 1, hgt + 1, r, r), 0);
    }
    SetLayeredWindowAttributes(mw, 0, opacity(alpha), LWA_ALPHA);
    SetWindowPos(mw, HWND_TOPMOST, x, y, w, hgt, SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW);
    redraw_menu();
}

/// Fades the menu with the card, and hides it once the card has no menu any more or is gone itself.
pub(crate) unsafe fn menu_follow(alpha: f32, gone: bool) {
    let mw = WND.get();
    if mw.is_null() || IsWindowVisible(mw) == 0 {
        return;
    }
    if gone || st(|s| s.menu.is_none()) {
        ShowWindow(mw, SW_HIDE);
    } else {
        SetLayeredWindowAttributes(mw, 0, opacity(alpha), LWA_ALPHA);
    }
}

pub(crate) unsafe fn redraw_menu() {
    let mw = WND.get();
    if !mw.is_null() { // null would repaint every window on the screen
        InvalidateRect(mw, null(), 0);
    }
}

unsafe extern "system" fn menu_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let y = (lp >> 16) as i16 as i32;
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => {
            if let Some(i) = menu_item_at(y) {
                if st(|s| s.menu.as_mut().is_some_and(|m| std::mem::replace(&mut m.hot, i) != i)) {
                    redraw_menu();
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(i) = menu_item_at(y) {
                run_menu(GetWindow(h, GW_OWNER), i);
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            buffered(h, |dc, w, hgt| draw_menu(dc, w, hgt));
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

unsafe fn draw_menu(dc: HDC, w: i32, hgt: i32) {
    let k = look();
    fill(dc, 0, 0, w, hgt, k.menu_bg);
    let Some((s, font, hot, items)) = st(|s| s.menu.as_ref().map(|m| (s.scale, s.fonts[F_PATH], m.hot, m.items.clone()))) else { return };
    let p = |v: i32| (v as f32 * s).round() as i32;
    let (pad, ih) = (p(MENU_PAD), p(MENU_ITEM_H));
    let mut g: *mut GpGraphics = null_mut();
    GdipCreateFromHDC(dc, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    if k.corners == Corners::Square || st(|s| s.round_with_region) { // Windows 11 draws the line around rounded corners itself
        shape(g, 0.0, 0.0, w as f32, hgt as f32, k.round(10.0 * s), k.border);
        shape(g, 1.0, 1.0, (w - 2) as f32, (hgt - 2) as f32, k.round(9.0 * s), k.menu_bg);
    }
    shape(g, pad as f32, (pad + hot as i32 * ih) as f32, (w - 2 * pad) as f32, ih as f32, k.round(7.0 * s), k.menu_hot);
    GdipDeleteGraphics(g);
    SetBkMode(dc, TRANSPARENT as i32);
    for (i, (item, label)) in items.into_iter().enumerate() {
        let y = pad + i as i32 * ih;
        let c = if item == MENU_PURGE { DANGER } else { k.text };
        text(dc, font, c, RECT { left: pad + p(12), top: y, right: w - pad, bottom: y + ih }, label, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_opens_at_the_pointer_and_to_its_other_side_where_the_monitor_ends() {
        let work = RECT { left: 0, top: 40, right: 1920, bottom: 1080 };
        let place = |x, y| menu_place(POINT { x, y }, (270, 300), &work);
        assert_eq!(place(1290, 400), (1290, 400), "past the right edge of the card, not of the screen");
        assert_eq!(place(1650, 780), (1650, 780), "just fits");
        assert_eq!(place(1651, 781), (1381, 481), "left of the pointer and above it");
        // a second monitor to the left of the first one
        let left = RECT { left: -1280, top: 0, right: 0, bottom: 720 };
        assert_eq!(menu_place(POINT { x: -10, y: 100 }, (270, 300), &left), (-280, 100));
        // no room on either side: on the monitor, whatever is under the pointer
        let small = RECT { left: 0, top: 0, right: 800, bottom: 400 };
        assert_eq!(menu_place(POINT { x: 100, y: 200 }, (270, 300), &small), (100, 0));
    }

    #[test]
    fn the_menu_window_is_outside_the_card_and_leaves_the_focus() {
        unsafe {
            let card = CreateWindowExW(WS_EX_TOOLWINDOW, wide("STATIC").as_ptr(), null(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), null_mut(), null());
            let front = GetForegroundWindow();
            let items = vec![(0, "a"), (4, "b"), (5, "c")];
            // alpha 0: the test shows nothing on the screen
            st(|s| *s = St { scale: 1.0, menu: Some(MenuSt { at: POINT { x: 60, y: 60 }, hot: 0, path: String::new(), items }), ..St::default() });
            show_menu(card);
            let (mw, mut rc): (HWND, RECT) = (WND.get(), zeroed());
            GetWindowRect(mw, &mut rc);
            assert_eq!((rc.right - rc.left, rc.bottom - rc.top), (270, 108), "its full size, though the card is 10 pixels wide");
            assert_eq!((IsWindowVisible(mw) != 0, GetWindow(mw, GW_OWNER)), (true, card));
            assert_eq!((SendMessageW(mw, WM_MOUSEACTIVATE, 0, 0), GetForegroundWindow()), (MA_NOACTIVATE as LRESULT, front));
            for (y, item) in [(0, 0), (37, 0), (38, 1), (107, 2)] {
                SendMessageW(mw, WM_MOUSEMOVE, 0, y << 16);
                assert_eq!(st(|s| s.menu.as_ref().unwrap().hot), item, "y {y}");
            }
            close_menu();
            assert_eq!(IsWindowVisible(mw), 0);
            DestroyWindow(card); // and the menu's window with it
            WND.set(null_mut());
            st(|s| *s = St::default());
        }
    }
}
