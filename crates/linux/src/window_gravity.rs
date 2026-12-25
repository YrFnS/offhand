//! Where a window manager is told to put a window it frames. A place is
//! that of one point of the window, its corner, the middle of a side or
//! its own middle, and the window manager puts the same point of the frame
//! there: which point is the window's gravity (ICCCM 4.1.2.3).
//!
//! The place is asked in the window's own gravity. A window manager may
//! keep the numbers it was asked for as ones in that gravity whatever
//! gravity the request named: openbox, asked in static gravity for a
//! window of north-west gravity, put the frame's corner there after the
//! next maximize and restore, and took no request for that place again.

/// The gravity that places the corner of the window's frame, and of a
/// window that names none.
const NORTH_WEST: u32 = 1;
/// The gravity that places the window itself and not its frame.
const STATIC: u32 = 10;

/// How a window is framed, and its gravity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Framed {
    pub(crate) gravity: u32,
    /// How wide the frame is on each side.
    pub(crate) left: i32,
    pub(crate) right: i32,
    pub(crate) top: i32,
    pub(crate) bottom: i32,
}

/// `Framed` from a window's `WM_NORMAL_HINTS` (ICCCM: the flags first, and
/// the gravity last of eighteen numbers, there when the flag `PWinGravity`
/// is set) and its `_NET_FRAME_EXTENTS` (left, right, top, bottom). A
/// window that has neither is of north-west gravity in no frame.
pub(crate) fn framed(hints: &[u32], extents: &[u32]) -> Framed {
    let named = hints.first().is_some_and(|flags| flags & (1 << 9) != 0);
    let gravity = hints.get(17).copied().filter(|_| named);
    let known = |gravity: &u32| (NORTH_WEST..=STATIC).contains(gravity);
    let width = |at: usize| {
        let width = extents.get(at).copied().unwrap_or(0);
        i32::try_from(width).unwrap_or(0)
    };
    Framed {
        gravity: gravity.filter(known).unwrap_or(NORTH_WEST),
        left: width(0),
        right: width(1),
        top: width(2),
        bottom: width(3),
    }
}

impl Framed {
    /// The place to ask for, so that the window's own corner comes to `at`.
    pub(crate) fn place(self, (x, y): (i32, i32)) -> (i32, i32) {
        // The nine gravities before static lie in rows of three, from the
        // north-west to the south-east.
        let (row, column) = match self.gravity {
            STATIC => return (x, y),
            gravity => ((gravity - 1) / 3, (gravity - 1) % 3),
        };
        let along = |third: u32, before: i32, after: i32| match third {
            0 => -before,
            1 => before.saturating_add(after) / 2 - before,
            _ => after,
        };
        (
            x.saturating_add(along(column, self.left, self.right)),
            y.saturating_add(along(row, self.top, self.bottom)),
        )
    }

    /// Whether a window that is resized alone keeps its corner where it is:
    /// in any other gravity another point of it stays.
    pub(crate) const fn keeps_corner(self) -> bool {
        matches!(self.gravity, NORTH_WEST | STATIC)
    }
}
