//! Which place on the person's display a watch window has, so that the
//! windows of several servers do not lie one over the other.
//!
//! The display is cut into squares, the same for every server whatever its
//! settings are. A place is a block of squares that holds the watch window
//! at its largest, with the gap beside it: the window's height follows what
//! it shows, and changes inside its place. The first place is the corner
//! `watch.corner` names; the others go up or down the display from there,
//! and then on in the next column.
//!
//! A server takes the first place whose squares nobody holds. It holds a
//! square by a kernel object of that name, a mutex no thread ever owns:
//! that it exists says that the square is taken. Windows removes it with
//! its last handle, which goes when the server ends, however it ends. So
//! servers agree on nothing but the names, those with another corner or
//! size too, and none moves when another ends. Another program that takes
//! the names costs places, and nothing else.
//!
//! With no place free, or no such object to be had, the window is in the
//! first place, over the one there, and looks for a free one at each look.

use std::iter;
use std::ops::Range;

use offhand_core::config::Watch;
use offhand_core::perception::Bounds;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

use super::place::{ends, largest, scaled};

/// The least side of a square, on a display at 100 percent: a quarter of
/// the default watch window with its gap, so that no room is lost to it.
const SQUARE: u32 = 94;

/// The display in one direction, across or down.
struct Side {
    /// How many pixels its squares share: all but the gap at one end.
    length: u32,
    squares: u32,
    /// How many squares a place takes.
    each: u32,
    /// Whether the places are counted from the right or the bottom.
    far: bool,
}

impl Side {
    fn new(length: u32, (most, margin): (u32, u32), dpi: u32, far: bool) -> Self {
        let length = length.saturating_sub(margin).max(1);
        let squares = (length / scaled(SQUARE, dpi).max(1)).max(1);
        let each = ((most + margin) * squares).div_ceil(length);
        Self {
            length,
            squares,
            each: each.clamp(1, squares),
            far,
        }
    }

    const fn places(&self) -> u32 {
        self.squares / self.each
    }

    /// The squares of place `at`, counted from the left or the top.
    const fn block(&self, at: u32) -> Range<u32> {
        let before = at * self.each;
        let first = if self.far {
            self.squares - before - self.each
        } else {
            before
        };
        first..first + self.each
    }

    /// `from`, where a window in the first place starts, in place `at`.
    fn moved(&self, from: i32, at: u32) -> i32 {
        let by = (at * self.each * self.length / self.squares) as i32;
        if self.far { from - by } else { from + by }
    }
}

/// The places a display has for the watch window of one server.
pub(super) struct Places {
    across: Side,
    down: Side,
    /// What the names of its squares begin with. Those of a display of
    /// another size or scale are others: its squares are not these.
    pub display: String,
}

impl Places {
    /// The places of a display whose work area is `work` and which has
    /// `dpi` dots to the inch.
    pub(super) fn new(work: Bounds, dpi: u32, watch: &Watch) -> Self {
        let size = largest(work, dpi, watch);
        let (right, bottom) = ends(watch.corner);
        Self {
            across: Side::new(work.width, size, dpi, right),
            down: Side::new(work.height, size, dpi, bottom),
            display: format!("offhand-watch-{}x{}-{dpi}", work.width, work.height),
        }
    }

    pub(super) const fn count(&self) -> u32 {
        self.across.places() * self.down.places()
    }

    /// The column and the row of place `number`, counted from the corner.
    const fn at(&self, number: u32) -> (u32, u32) {
        let rows = self.down.places();
        (number / rows, number % rows)
    }

    /// Where a window laid out in the first place is in place `number`.
    pub(super) fn moved(&self, window: Bounds, number: u32) -> Bounds {
        let (column, row) = self.at(number);
        Bounds {
            x: self.across.moved(window.x, column),
            y: self.down.moved(window.y, row),
            ..window
        }
    }

    /// Holds every square of place `number`, or none of them.
    fn take(&self, number: u32) -> Option<Vec<Held>> {
        if number >= self.count() {
            return None;
        }
        let (column, row) = self.at(number);
        let rows = self.down.block(row);
        self.across
            .block(column)
            .flat_map(|x| rows.clone().map(move |y| (x, y)))
            .map(|(x, y)| Held::take(&format!("Local\\{}-{x}-{y}", self.display)))
            .collect()
    }
}

/// One square, held for as long as this lives.
struct Held(HANDLE);

impl Held {
    /// None when somebody has the square, and when Windows makes no object
    /// of that name: one of another kind, or one this program may not open.
    fn take(name: &str) -> Option<Self> {
        let name = HSTRING::from(name);
        // SAFETY: the name ends in a zero and outlives the call, which is
        // given no security attributes, as it allows.
        let held = Self(unsafe { CreateMutexW(None, false, &name) }.ok()?);
        // SAFETY: the call takes no argument. It gives what the one above
        // left, which says so when the object was there already.
        let there = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        (!there).then_some(held)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: the handle came from `CreateMutexW` and is closed once.
        _ = unsafe { CloseHandle(self.0) };
    }
}

/// The place of one server's watch window, kept while the server shows one,
/// through a window that is made again.
#[derive(Default)]
pub(super) struct Spot {
    /// 0 is the corner.
    number: u32,
    /// The squares of that place: none for a window that found none free.
    held: Vec<Held>,
    /// The display they are on, as `Places` names it.
    display: String,
}

impl Spot {
    /// The number of its place among `places`. It takes one when it has
    /// none on that display: first the one with the number it had, so that
    /// the windows keep their order on a display with room for them all.
    pub(super) fn settle(&mut self, places: &Places) -> u32 {
        if self.held.is_empty() || self.display != places.display {
            let mut numbers = iter::once(self.number).chain(0..places.count());
            let free = numbers.find_map(|number| Some((number, places.take(number)?)));
            (self.number, self.held) = free.unwrap_or_default();
            self.display.clone_from(&places.display);
        }
        self.number
    }
}
