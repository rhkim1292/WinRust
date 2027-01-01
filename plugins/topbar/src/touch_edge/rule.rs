//! The finger at the screen's edge: where the strip lies, what counts as a swipe, and how long a bar called that way stays.
//! Pure, tested on the host.

use crate::workarea::Edge;

/// How long a bar called by a finger stays without being touched, ms. A finger does not rest over the bar as a mouse does, so
/// the usual hide delay (which may be "immediately") would take the bar away before the next tap.
pub(crate) const HOLD_MS: u64 = 4000;

/// The strip along `edge` of the monitor `mon` ([left, top, right, bottom]), `depth` pixels deep.
pub(crate) fn strip(edge: Edge, [l, t, r, b]: [i32; 4], depth: i32) -> [i32; 4] {
    match edge {
        Edge::Left => [l, t, l + depth, b],
        Edge::Right => [r - depth, t, r, b],
        Edge::Top => [l, t, r, t + depth],
        Edge::Bottom => [l, b - depth, r, b],
    }
}

/// A finger that went from `from` to `to` swiped in from `edge`: at least `need` pixels away from it, and more that way than along it.
pub(crate) fn is_swipe(edge: Edge, from: (i32, i32), to: (i32, i32), need: i32) -> bool {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let (inward, along) = match edge {
        Edge::Left => (dx, dy),
        Edge::Right => (-dx, dy),
        Edge::Top => (dy, dx),
        Edge::Bottom => (-dy, dx),
    };
    inward >= need && inward > along.abs()
}

/// What keeps a bar open that is used with a finger.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct Hold {
    until: u64,
    at: Option<(i32, i32)>, // where the finger left the pointer: a tap takes it along, a swipe on the strip does not move it
}

impl Hold {
    /// A finger called or tapped the bar, and the pointer is at `pointer` now.
    pub(crate) fn by_finger(now: u64, pointer: (i32, i32)) -> Self {
        Self { until: now + HOLD_MS, at: Some(pointer) }
    }

    /// The pointer is only where a finger left it: nobody is holding it over the bar.
    pub(crate) fn left_by_finger(&self, pointer: (i32, i32)) -> bool {
        self.at == Some(pointer)
    }

    /// The bar stays. A pointer that went elsewhere (a tap next to the bar, the mouse) ends the hold at once.
    pub(crate) fn keeps(&mut self, now: u64, pointer: (i32, i32), over_bar: bool) -> bool {
        if !over_bar && !self.left_by_finger(pointer) {
            *self = Self::default();
        }
        now < self.until
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: [i32; 4] = [100, 50, 2020, 1130];

    #[test]
    fn the_strip_lies_along_the_bars_edge() {
        assert_eq!(strip(Edge::Bottom, MON, 12), [100, 1118, 2020, 1130]);
        assert_eq!(strip(Edge::Top, MON, 12), [100, 50, 2020, 62]);
        assert_eq!(strip(Edge::Left, MON, 12), [100, 50, 112, 1130]);
        assert_eq!(strip(Edge::Right, MON, 12), [2008, 50, 2020, 1130]);
    }

    #[test]
    fn only_a_move_away_from_the_edge_is_a_swipe() {
        let at = (1000, 1125);
        assert!(is_swipe(Edge::Bottom, at, (1000, 1100), 24));
        assert!(is_swipe(Edge::Bottom, at, (1020, 1100), 24)); // a little slanted
        assert!(!is_swipe(Edge::Bottom, at, (1000, 1102), 24)); // too short yet
        assert!(!is_swipe(Edge::Bottom, at, at, 24)); // a tap
        assert!(!is_swipe(Edge::Bottom, at, (1100, 1095), 24)); // along the edge
        assert!(!is_swipe(Edge::Bottom, at, (1000, 1160), 24)); // the other way
        assert!(is_swipe(Edge::Top, (1000, 52), (1000, 80), 24));
        assert!(is_swipe(Edge::Left, (102, 500), (130, 505), 24));
        assert!(is_swipe(Edge::Right, (2018, 500), (1990, 495), 24));
        assert!(!is_swipe(Edge::Right, (2018, 500), (2050, 500), 24));
    }

    #[test]
    fn a_called_bar_waits_for_the_finger_and_leaves_after_it() {
        let pointer = (700, 300);
        let mut h = Hold::by_finger(1000, pointer);
        assert!(h.keeps(1000, pointer, false));
        assert!(h.keeps(1000 + HOLD_MS - 1, pointer, false));
        assert!(!h.keeps(1000 + HOLD_MS, pointer, false));
    }

    #[test]
    fn a_tap_elsewhere_ends_the_hold_for_good() {
        let mut h = Hold::by_finger(1000, (700, 300));
        assert!(!h.keeps(1500, (400, 400), false));
        assert!(!h.keeps(1600, (700, 300), false));
    }

    #[test]
    fn a_tap_on_the_bar_holds_it_anew_but_the_parked_pointer_does_not() {
        let mut h = Hold::by_finger(1000, (700, 300));
        assert!(h.keeps(4000, (900, 1100), true)); // the tap took the pointer to the bar, its message is still to come
        h = Hold::by_finger(4000, (900, 1100));
        assert!(h.left_by_finger((900, 1100)));
        assert!(!h.left_by_finger((901, 1100))); // the mouse moved: it counts as over the bar again
        assert!(h.keeps(4000 + HOLD_MS - 1, (900, 1100), false));
        assert!(!h.keeps(4000 + HOLD_MS, (900, 1100), false));
    }

    #[test]
    fn a_bar_called_over_a_parked_pointer_still_leaves() {
        let pointer = (900, 1100); // where the last tap on the bar left it
        let mut h = Hold::by_finger(1000, pointer);
        assert!(h.keeps(1500, pointer, true));
        assert!(!h.keeps(1000 + HOLD_MS, pointer, true) && h.left_by_finger(pointer));
    }

    #[test]
    fn nothing_is_held_without_a_finger() {
        let mut h = Hold::default();
        assert!(!h.keeps(0, (0, 0), false) && !h.keeps(5, (3, 3), true));
        assert!(!h.left_by_finger((0, 0)));
    }
}
