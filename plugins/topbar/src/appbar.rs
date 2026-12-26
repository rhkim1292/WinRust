//! Other programs' appbars (YASB, a sidebar) while no Explorer runs: SHAppBarMessage goes to our Shell_TrayWnd, and what
//! Explorer's taskbar would do with it is done here. A bar registers (ABM_NEW), claims a strip of a screen edge
//! (ABM_SETPOS) and gives it back (ABM_REMOVE, or its window is gone). `clear` takes the strips out of every work area
//! this bar sets or checks; without it they were set back to the whole monitor within a second.

use super::*;

/// On the bar, with a procedure of its own. A bar that registers again (on TaskbarCreated) gives its strip up and claims it
/// back within a few ms: waiting for the end of that keeps the windows from jumping.
const TIMER: usize = 0x4142;
const SETTLE_MS: u32 = 150;

/// What SHAppBarMessage was called with. APPBARDATA is at the start of the message, the same in both layouts: hWnd at 4,
/// uCallbackMessage at 8, uEdge at 0x0C, rc at 0x10.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Data {
    hwnd: isize,
    callback: u32,
    pub(crate) edge: u32,
    rc: [i32; 4],
}

/// A registered appbar; `strip` is its edge and the rectangle it holds, `None` until it claims one.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Appbar {
    hwnd: isize,
    callback: u32,
    strip: Option<(u32, [i32; 4])>,
}

thread_local! {
    static BARS: RefCell<Vec<Appbar>> = const { RefCell::new(Vec::new()) }; // in the order they registered
    static SETTLING: Cell<bool> = const { Cell::new(false) }; // TIMER runs: the work area follows when it ends
}

pub(crate) fn data(d: &[u8]) -> Option<Data> {
    let i = |o: usize| i32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    (d.len() >= 0x28).then(|| Data { hwnd: i(4) as isize, callback: i(8) as u32, edge: i(12) as u32, rc: [i(16), i(20), i(24), i(28)] })
}

/// `work` without the strip `rc` on `edge` of the monitor `m`. A strip belongs to the monitor its middle is on. One over
/// half of the screen, or off its edge, is a mistake of its program and takes nothing.
fn without(m: [i32; 4], work: [i32; 4], (edge, rc): (u32, [i32; 4])) -> [i32; 4] {
    let (x, y) = ((rc[0] + rc[2]) / 2, (rc[1] + rc[3]) / 2);
    if rc[0] >= rc[2] || rc[1] >= rc[3] || x < m[0] || x >= m[2] || y < m[1] || y >= m[3] {
        return work;
    }
    let ([l, t, r, b], half) = (work, [(m[2] - m[0]) / 2, (m[3] - m[1]) / 2]);
    match edge {
        ABE_LEFT if rc[2] - m[0] <= half[0] => [l.max(rc[2]), t, r, b],
        ABE_TOP if rc[3] - m[1] <= half[1] => [l, t.max(rc[3]), r, b],
        ABE_RIGHT if m[2] - rc[0] <= half[0] => [l, t, r.min(rc[0]), b],
        ABE_BOTTOM if m[3] - rc[1] <= half[1] => [l, t, r, b.min(rc[1])],
        _ => work,
    }
}

/// The rectangle a bar gets for the one it asked for: moved in from its edge past what is `free` there. Like Explorer's
/// answer it keeps the far side, so it can come back empty; the bar then asks for another one.
fn allot(edge: u32, rc: [i32; 4], free: [i32; 4]) -> [i32; 4] {
    let [l, t, r, b] = rc;
    match edge {
        ABE_LEFT => [l.max(free[0]), t, r, b],
        ABE_TOP => [l, t.max(free[1]), r, b],
        ABE_RIGHT => [l, t, r.min(free[2]), b],
        ABE_BOTTOM => [l, t, r, b.min(free[3])],
        _ => rc,
    }
}

/// Registers, removes or places a bar. (what SHAppBarMessage returns, the rectangle to hand back, the strips changed)
/// `free` is the work area left by the bar's own strip and by the appbars given to it.
fn apply(bars: &mut Vec<Appbar>, msg: u32, d: Data, free: impl Fn(&[Appbar]) -> [i32; 4]) -> (bool, Option<[i32; 4]>, bool) {
    let at = bars.iter().position(|b| b.hwnd == d.hwnd);
    match (msg, at) {
        (ABM_NEW, None) => {
            bars.push(Appbar { hwnd: d.hwnd, callback: d.callback, strip: None });
            (true, None, false)
        }
        (ABM_REMOVE, Some(i)) => (true, None, bars.remove(i).strip.is_some()),
        (ABM_REMOVE | ABM_ACTIVATE | ABM_WINDOWPOSCHANGED, _) => (true, None, false),
        (ABM_QUERYPOS | ABM_SETPOS, _) if d.edge <= ABE_BOTTOM => {
            // only the bars registered before this one stand between it and the edge: two bars cannot push each other around
            let rc = allot(d.edge, d.rc, free(&bars[..at.unwrap_or(bars.len())]));
            let Some(i) = at.filter(|_| msg == ABM_SETPOS) else { return (true, Some(rc), false) };
            let strip = Some((d.edge, rc));
            (true, Some(rc), std::mem::replace(&mut bars[i].strip, strip) != strip)
        }
        _ => (false, None, false),
    }
}

fn clear_of(bars: &[Appbar], m: [i32; 4], work: [i32; 4]) -> [i32; 4] {
    bars.iter().filter_map(|b| b.strip).fold(work, |w, s| without(m, w, s))
}

/// `work` on the monitor `m` without the strips other programs' bars hold there.
pub(crate) fn clear(m: [i32; 4], work: [i32; 4]) -> [i32; 4] {
    BARS.with_borrow_mut(|bars| {
        let known = bars.len();
        bars.retain(|b| unsafe { IsWindow(b.hwnd as HWND) } != 0); // closed or killed without ABM_REMOVE
        if bars.len() != known {
            reset_drift_gate(); // its strip comes back now, however often the work area was put right this minute
        }
        clear_of(bars, m, work)
    })
}

/// True for the moment between a changed strip and `settled`: the work area is behind on purpose, not drifted.
pub(crate) fn settling() -> bool {
    SETTLING.get()
}

/// The current work area `now` as `workarea::drifted` compares it with what our bar leaves (`own`): `own` when only the
/// strips of other programs' bars are missing from it, an empty one when it is anything else.
pub(crate) fn seen(m: [i32; 4], own: [i32; 4], now: [i32; 4]) -> [i32; 4] {
    if holds(m, own, now) { own } else { [0; 4] }
}

/// True when the work area `now` is what our bar (`own`) and the strips of other programs' bars leave of the monitor `m`.
pub(crate) fn holds(m: [i32; 4], own: [i32; 4], now: [i32; 4]) -> bool {
    now == clear(m, own)
}

/// The monitor under the middle of `rc` and what our own bar leaves of it.
unsafe fn own_area(rc: [i32; 4]) -> ([i32; 4], [i32; 4]) {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(POINT { x: (rc[0] + rc[2]) / 2, y: (rc[1] + rc[3]) / 2 }, MONITOR_DEFAULTTONEAREST), &mut mi);
    let m = [mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right, mi.rcMonitor.bottom];
    (m, placement::own_work(m))
}

/// Answers one SHAppBarMessage of another program: what it returns, and the rectangle for ABM_QUERYPOS / ABM_SETPOS.
pub(crate) unsafe fn answer(msg: u32, d: Data) -> (bool, Option<[i32; 4]>) {
    let bar = BAR.load(Relaxed) as HWND;
    // our own bar sets its work area itself (place). Told by its process: it registers before BAR is set, and was then kept
    // here with the strip it had at the start
    if IsWindow(d.hwnd as HWND) == 0 || pid_of(d.hwnd as HWND) == std::process::id() {
        return (false, None);
    }
    let (said, rc, changed) = BARS.with_borrow_mut(|bars| {
        apply(bars, msg, d, |before| {
            let (m, own) = own_area(d.rc);
            clear_of(before, m, own)
        })
    });
    if changed && !bar.is_null() {
        SETTLING.set(SetTimer(bar, TIMER, SETTLE_MS, Some(settled)) != 0);
        // the others may take the room that came free, or have to make some
        for b in BARS.with_borrow(|b| b.clone()).iter().filter(|b| b.hwnd != d.hwnd && b.callback != 0) {
            PostMessageW(b.hwnd as HWND, b.callback, ABN_POSCHANGED as usize, 0);
        }
    }
    (said, rc)
}

/// Explorer runs beside us (started for Settings) and answers this one. A bar that registered with us before and changes
/// its strip or leaves now is Explorer's from here on: kept here as well, its old strip would stay reserved for good.
pub(crate) unsafe fn forwarded(d: &[u8]) {
    let Some(((msg, ..), data)) = tray::appbar_request(d).zip(data(d)) else { return };
    if matches!(msg, ABM_SETPOS | ABM_REMOVE) {
        answer(ABM_REMOVE, data);
    }
}

unsafe extern "system" fn settled(bar: HWND, _: u32, id: usize, _: u32) {
    KillTimer(bar, id);
    SETTLING.set(false);
    if work_area_drifted() {
        reset_drift_gate(); // a bar asked for this: not one of Explorer's corrections the gate counts
        fix_work_area_drift(bar);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: [i32; 4] = [0, 0, 2560, 1440];
    const LEFT: [i32; 4] = [-2560, 0, 0, 1440];
    const TOP: [i32; 4] = [0, 0, 2560, 57];

    fn d(hwnd: isize, edge: u32, rc: [i32; 4]) -> Data {
        Data { hwnd, callback: 0x464, edge, rc }
    }

    #[test]
    fn reads_the_callers_appbardata() {
        // as captured from a 64-bit program: cbSize, hWnd, uCallbackMessage, uEdge, rc
        let mut raw = vec![0u8; 0x40];
        for (i, v) in [0x28, 0x0033_083E, 0x464, 1, -2560, 0, 0, 57].into_iter().enumerate() {
            raw[i * 4..i * 4 + 4].copy_from_slice(&i32::to_le_bytes(v));
        }
        assert_eq!(data(&raw), Some(d(0x0033_083E, ABE_TOP, [-2560, 0, 0, 57])));
        assert_eq!(data(&raw[..0x27]), None);
    }

    #[test]
    fn a_strip_leaves_the_work_area_of_its_own_monitor_only() {
        assert_eq!(without(M, M, (ABE_TOP, TOP)), [0, 57, 2560, 1440]);
        assert_eq!(without(LEFT, LEFT, (ABE_TOP, TOP)), LEFT);
        assert_eq!(without(LEFT, LEFT, (ABE_LEFT, [-2560, 0, -2500, 1440])), [-2500, 0, 0, 1440]);
        assert_eq!(without(M, M, (ABE_RIGHT, [2500, 0, 2560, 1440])), [0, 0, 2500, 1440]);
        // our own bar at the bottom keeps its strip, and the wider of two on one edge counts
        assert_eq!(without(M, [0, 0, 2560, 1380], (ABE_BOTTOM, [0, 1400, 2560, 1440])), [0, 0, 2560, 1380]);
    }

    #[test]
    fn a_senseless_strip_takes_nothing() {
        assert_eq!(without(M, M, (ABE_TOP, [0, 0, 2560, 1000])), M);
        assert_eq!(without(M, M, (ABE_TOP, [0, 57, 2560, 57])), M); // empty
        assert_eq!(without(M, M, (9, TOP)), M);
    }

    #[test]
    fn a_bar_holds_its_strip_from_setpos_to_remove() {
        let (mut bars, free) = (vec![], |b: &[Appbar]| clear_of(b, M, M));
        assert_eq!(apply(&mut bars, ABM_SETPOS, d(1, ABE_TOP, TOP), free), (true, Some(TOP), false)); // not registered
        assert_eq!(clear_of(&bars, M, M), M);
        assert_eq!(apply(&mut bars, ABM_NEW, d(1, ABE_TOP, TOP), free), (true, None, false));
        assert_eq!(apply(&mut bars, ABM_NEW, d(1, ABE_TOP, TOP), free), (false, None, false)); // twice
        assert_eq!(apply(&mut bars, ABM_QUERYPOS, d(1, ABE_TOP, TOP), free), (true, Some(TOP), false));
        assert_eq!(clear_of(&bars, M, M), M); // asking takes nothing
        assert_eq!(apply(&mut bars, ABM_SETPOS, d(1, ABE_TOP, TOP), free), (true, Some(TOP), true));
        assert_eq!(apply(&mut bars, ABM_SETPOS, d(1, ABE_TOP, TOP), free), (true, Some(TOP), false)); // nothing new
        assert_eq!(clear_of(&bars, M, M), [0, 57, 2560, 1440]);
        assert_eq!(apply(&mut bars, ABM_REMOVE, d(1, ABE_TOP, TOP), free), (true, None, true));
        assert_eq!(clear_of(&bars, M, M), M);
    }

    #[test]
    fn a_later_bar_on_the_same_edge_goes_under_the_first() {
        let (mut bars, free) = (vec![], |b: &[Appbar]| clear_of(b, M, M));
        for h in [1, 2] {
            apply(&mut bars, ABM_NEW, d(h, 0, TOP), free);
        }
        apply(&mut bars, ABM_SETPOS, d(1, ABE_TOP, TOP), free);
        assert_eq!(apply(&mut bars, ABM_SETPOS, d(2, ABE_TOP, [0, 0, 2560, 90]), free).1, Some([0, 57, 2560, 90]));
        // the first one asks again: the second does not push it away
        assert_eq!(apply(&mut bars, ABM_SETPOS, d(1, ABE_TOP, TOP), free), (true, Some(TOP), false));
        assert_eq!(clear_of(&bars, M, M), [0, 90, 2560, 1440]);
    }

    #[test]
    fn our_own_bar_on_the_edge_comes_first() {
        let mut bars = vec![];
        let free = |b: &[Appbar]| clear_of(b, M, [0, 40, 2560, 1440]);
        apply(&mut bars, ABM_NEW, d(1, ABE_TOP, TOP), free);
        assert_eq!(apply(&mut bars, ABM_SETPOS, d(1, ABE_TOP, TOP), free).1, Some([0, 40, 2560, 57]));
    }

    #[test]
    fn a_lost_strip_counts_as_drift_and_a_held_one_does_not() {
        let me = unsafe { GetDesktopWindow() } as isize; // any window that exists
        BARS.set(vec![Appbar { hwnd: me, callback: 0, strip: Some((ABE_TOP, TOP)) }]);
        assert_eq!(seen(M, M, [0, 57, 2560, 1440]), M);
        assert_ne!(seen(M, M, M), M);
        assert!(!holds(M, M, M)); // just claimed: the monitor still has its whole area and needs the repair
        assert_eq!(seen(LEFT, LEFT, LEFT), LEFT);
        BARS.set(vec![Appbar { hwnd: 1, callback: 0, strip: Some((ABE_TOP, TOP)) }]); // its window is gone
        assert_eq!(clear(M, M), M);
        assert!(BARS.with_borrow(|b| b.is_empty()));
    }

    #[test]
    fn our_own_bar_is_never_kept_as_another_programs() {
        unsafe {
            let w = CreateWindowExW(0, wide("STATIC").as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), null_mut(), null());
            assert_eq!(answer(ABM_NEW, d(w as isize, ABE_TOP, TOP)), (false, None));
            assert!(BARS.with_borrow(|b| b.is_empty()));
            DestroyWindow(w);
        }
    }

    #[test]
    fn a_vanished_bar_gives_its_strip_back_even_when_the_corrections_are_used_up() {
        unsafe {
            while may_fix_drift() {}
            BARS.set(vec![Appbar { hwnd: 1, callback: 0, strip: Some((ABE_TOP, TOP)) }]);
            assert_ne!(seen(M, M, [0, 57, 2560, 1440]), M);
            assert!(may_fix_drift());
        }
    }
}
