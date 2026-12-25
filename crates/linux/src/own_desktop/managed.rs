//! The rules of `manager` that need no server: where a new window goes, what
//! comes to the front with one, and what a message asks.

use offhand_core::perception::Bounds;
use x11rb::protocol::xproto::Window as Id;

/// How far beside the last one a window goes that names no place, across
/// and down.
const STEP: u32 = 28;
/// How many such steps there are before the next window is at the corner
/// again.
const STEPS: u32 = 8;

/// How a window is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fold {
    None,
    Minimized,
    Maximized,
    Full,
}

/// One window that is managed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Client {
    pub(crate) id: Id,
    /// Its place while it is neither full nor folded.
    pub(crate) place: Bounds,
    pub(crate) fold: Fold,
    /// The window it says it is a dialog of.
    pub(crate) of: Option<Id>,
}

/// What decides where a new window goes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Places {
    pub(crate) screen: (u32, u32),
    /// The place of the window it is a dialog of.
    pub(crate) of: Option<Bounds>,
    /// Its app asks for the place it has.
    pub(crate) asked: bool,
    /// How many windows came before it.
    pub(crate) beside: u32,
}

impl Places {
    /// The place of a window that its app made as `now`: whole on the
    /// screen, and no larger than that.
    pub(crate) fn of(&self, now: Bounds) -> Bounds {
        let (width, height) = (now.width.min(self.screen.0), now.height.min(self.screen.1));
        let (x, y) = match self.of {
            _ if self.asked => (now.x, now.y),
            Some(of) => (
                middle(of.x, of.width, width),
                middle(of.y, of.height, height),
            ),
            None => {
                let step = (self.beside % STEPS * STEP).cast_signed();
                (step, step)
            }
        };
        let held = |at: i32, size: u32, screen: u32| {
            let most = i32::try_from(screen - size).unwrap_or(i32::MAX);
            at.clamp(0, most)
        };
        Bounds {
            x: held(x, width, self.screen.0),
            y: held(y, height, self.screen.1),
            width,
            height,
        }
    }
}

/// Where a size of `size` starts whose middle is that of `over`, which
/// starts at `at`.
fn middle(at: i32, over: u32, size: u32) -> i32 {
    let half = |size: u32| i32::try_from(size / 2).unwrap_or(i32::MAX);
    at.saturating_add(half(over)).saturating_sub(half(size))
}

/// Whether `hints`, a `WM_NORMAL_HINTS`, says that the person or the app
/// chose the window's place (`USPosition`, `PPosition`).
pub(crate) fn asks_for_a_place(hints: &[u32]) -> bool {
    hints.first().is_some_and(|flags| flags & (1 | 1 << 2) != 0)
}

/// `stack`, from the back to the front, with `id` brought to the front:
/// below it the windows it is a dialog of, and above it its own dialogs, in
/// the order they had. `of` says which window one is a dialog of.
pub(crate) fn raised(stack: &[Id], id: Id, of: impl Fn(Id) -> Option<Id>) -> Vec<Id> {
    // Owners can go round, so no more are followed than there are windows.
    let above = |from: Id| {
        let mut line = Vec::new();
        let mut at = from;
        while let Some(up) = of(at).filter(|up| *up != from && !line.contains(up)) {
            line.push(up);
            at = up;
        }
        line
    };
    let owners = above(id);
    let group = |&other: &Id| {
        if other == id {
            1
        } else if owners.contains(&other) {
            0
        } else if above(other).contains(&id) {
            2
        } else {
            -1
        }
    };
    let mut raised = stack.to_vec();
    raised.sort_by_key(group);
    // Among the owners the nearest is the front-most.
    let first = raised.iter().position(|other| owners.contains(other));
    if let Some(first) = first {
        let far = |id: &Id| owners.iter().position(|owner| owner == id);
        let last = first + raised.iter().filter(|id| owners.contains(id)).count();
        raised[first..last].sort_by_key(|id| std::cmp::Reverse(far(id)));
    }
    raised
}

/// `was`, changed as the numbers of a `_NET_MOVERESIZE_WINDOW` ask: the
/// flags in the first say which of the other four count. No window here has
/// a frame, so the gravity it names changes nothing.
pub(crate) fn moved(was: Bounds, data: [u32; 5]) -> Bounds {
    let asked = |at: u32| data[0] & 1 << (8 + at) != 0;
    let [_, x, y, width, height] = data;
    Bounds {
        x: if asked(0) { x.cast_signed() } else { was.x },
        y: if asked(1) { y.cast_signed() } else { was.y },
        width: if asked(2) { width.max(1) } else { was.width },
        height: if asked(3) { height.max(1) } else { was.height },
    }
}

/// How a window that is `now` is shown once a `_NET_WM_STATE` took `fold`
/// away (0), added it (1) or changed it (2).
pub(crate) fn toggled(now: Fold, fold: Fold, how: u32) -> Fold {
    match how {
        1 => fold,
        2 if now != fold => fold,
        _ if now == fold => Fold::None,
        _ => now,
    }
}
