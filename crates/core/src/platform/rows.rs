//! Whether a list has rows that its app made no element for.
//!
//! Many a list makes the elements of the rows on screen and of a few around
//! them alone, so the others are in no snapshot. Nothing in the tree says
//! so. An app can say how many rows there are, as that of a table does, or
//! how much of its height the list shows, as that of all that scroll does.

/// What a platform read of a list that scrolls up and down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadedRows {
    /// The rows that have an element, and those of them on screen.
    pub loaded: usize,
    pub on_screen: usize,
    /// The most rows on screen that stand side by side: 1 in a list, more in
    /// a grid of icons.
    pub side_by_side: usize,
    /// How many rows there are, where the app says it.
    pub all: Option<usize>,
    /// How much of the height of all rows the list shows, in percent.
    pub view_percent: f64,
}

impl LoadedRows {
    /// Whether rows are missing among those loaded.
    ///
    /// The app's own count says it for certain when it is the larger one. It
    /// proves nothing otherwise: a grid may count its lines, each of several
    /// rows. Then the height says it. If all rows were loaded, the part of
    /// them that `view_percent` is would have room in the list, and no more
    /// are on screen than that and the two lines that are cut at its edges.
    /// Rows of one height are taken for granted: where the ones on screen are
    /// far lower than the rest, it says yes of a list that is loaded whole,
    /// and where few are missing it may say no.
    pub fn some_missing(&self) -> bool {
        if self.loaded == 0 {
            return false;
        }
        if self.all.is_some_and(|all| all > self.loaded) {
            return true;
        }
        if !(self.view_percent > 0.0 && self.view_percent < 100.0) {
            return false;
        }
        let room = self.loaded as f64 * self.view_percent / 100.0;
        let whole = self.on_screen.saturating_sub(2 * self.side_by_side);
        // With no whole row on screen: rows half as high again as twice the
        // list are rarer than a list that is not loaded.
        room < (whole as f64).max(0.5)
    }
}
