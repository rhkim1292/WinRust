//! A finger swiped in from the screen's edge brings a hidden bar back (off by default). Windows' own edge swipes are switched off for
//! that (policy.rs). While the bar is away a strip lies along its edge, too faint to see, and takes the finger; the mouse never
//! meets it, as it leaves when the pointer comes near. rule.rs has the rules.

mod policy;
mod rule;

use super::*;
use rule::Hold;

const DEPTH: i32 = 12; // how far from the edge a swipe may start, and how far it has to go: px at 100 %
const LENGTH: i32 = 24;

thread_local! {
    static STRIP: Cell<HWND> = const { Cell::new(null_mut()) };
    static PLACE: Cell<Option<[i32; 4]>> = const { Cell::new(None) }; // where the strip is shown; None: hidden
    static FINGER: Cell<Option<(u16, (i32, i32))>> = const { Cell::new(None) }; // the finger on the strip: its id and where it came down
    static HOLD: Cell<Hold> = Cell::new(Hold::default());
}

fn on() -> bool {
    opt(Opt::TouchSwipe) != 0
}

unsafe fn pointer() -> (i32, i32) {
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    (pt.x, pt.y)
}

/// When the bar starts. A backup left by a bar that was killed is given back if the setting is off now.
pub(crate) fn start() {
    if on() { policy::take(); } else { policy::give_back(); }
}

/// When the bar stops, and for `topbar --restore`.
pub(crate) fn stop() {
    policy::give_back();
}

/// The setting was switched.
pub(crate) unsafe fn toggled() {
    if if on() { policy::take() } else { policy::give_back() } {
        policy::restart_stand_in_shell();
    }
    sync();
}

/// Shows the strip while the bar is away and hides it otherwise. Called with every look at the pointer, so it does nothing when
/// nothing changed. A finger on the strip keeps it: its moves come to this window until it is lifted.
pub(crate) unsafe fn sync() {
    if FINGER.get().is_some() {
        return;
    }
    let at = pointer();
    let want = (on() && EDGE.get().0 && DESK_HIDE.load(Relaxed) && BAR_P.get() <= 0.0 && !FULLSCREEN.load(Relaxed))
        .then(|| rule::strip(second::current_edge(), barmon::rect(), sc(DEPTH)))
        .filter(|&r| !point_in_rect(r, at) || HOLD.get().left_by_finger(at));
    if want == PLACE.get() {
        return;
    }
    match want {
        Some([l, t, r, b]) => {
            let w = window();
            if w.is_null() {
                return;
            }
            SetWindowPos(w, HWND_TOPMOST, l, t, r - l, b - t, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        None => { ShowWindow(STRIP.get(), SW_HIDE); }
    }
    PLACE.set(want);
}

/// The strip's window, made when it is first needed.
unsafe fn window() -> HWND {
    if STRIP.get().is_null() {
        let (hi, class) = (GetModuleHandleW(null()), wide("topbar_touch_edge"));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(strip_proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() });
        let w = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hi, null());
        if !w.is_null() {
            SetLayeredWindowAttributes(w, 0, 1, LWA_ALPHA); // 1 of 255: not seen, but hit (0 would let the finger through)
        }
        STRIP.set(w);
    }
    STRIP.get()
}

/// Only fingers and pens send WM_POINTER here. Answered in full, so Windows makes no mouse click of them.
unsafe extern "system" fn strip_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let id = wp as u16;
    let at = (lp as i16 as i32, (lp >> 16) as i16 as i32); // on the screen
    match msg {
        WM_POINTERDOWN => FINGER.set(Some((id, at))),
        WM_POINTERUPDATE => {
            if FINGER.get().is_some_and(|(i, from)| i == id && rule::is_swipe(second::current_edge(), from, at, sc(LENGTH))) && BAR_P.get() <= 0.0 {
                call_bar();
            }
        }
        WM_POINTERUP | WM_POINTERCAPTURECHANGED => {
            if FINGER.get().is_some_and(|(i, _)| i == id) {
                FINGER.set(None);
                sync();
            }
        }
        WM_MOUSEACTIVATE | WM_POINTERACTIVATE => return MA_NOACTIVATE as LRESULT, // PA_NOACTIVATE is the same 3
        WM_DPICHANGED => {} // sync places it, in real pixels
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}

unsafe fn call_bar() {
    let bar = BAR.load(Relaxed) as HWND;
    HOLD.set(Hold::by_finger(now_ms(), pointer()));
    fs_update(bar);
    dim::wake(bar);
}

/// A mouse message of the bar that Windows made of a finger: the bar stays a while longer, and the pointer the finger left there
/// does not hold it for ever.
pub(crate) unsafe fn bar_touched(msg: u32) {
    const SIGNATURE: u32 = 0xFF51_5700; // MI_WP_SIGNATURE: a pen or a finger
    if on() && matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN) && GetMessageExtraInfo() as u32 & 0xFFFF_FF00 == SIGNATURE {
        HOLD.set(Hold::by_finger(now_ms(), pointer()));
    }
}

/// Whether the pointer holds the bar open, and whether a finger does, from where the pointer is and whether that is over the bar.
pub(crate) unsafe fn holds(pt: POINT, over_bar: bool) -> (bool, bool) {
    let (mut hold, at) = (HOLD.get(), (pt.x, pt.y));
    let finger = hold.keeps(now_ms(), at, over_bar);
    HOLD.set(hold);
    (over_bar && !hold.left_by_finger(at), finger)
}
