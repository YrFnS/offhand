//! What stands behind the element handles of each window's latest
//! snapshot: the object on the accessibility bus that each was given out
//! for. One snapshot is kept for each window, so memory grows with the
//! windows read, not with the snapshots taken.

use crate::tree::Kept;

/// One snapshot's elements, in handle order starting at `first`.
struct Snapshot {
    window: u64,
    first: u64,
    elements: Vec<Kept>,
}

#[derive(Default)]
pub(crate) struct Handles {
    snapshots: Vec<Snapshot>,
}

impl Handles {
    /// Ends the life of the handles of every window `listed` is false for.
    pub(crate) fn retain(&mut self, listed: impl Fn(u64) -> bool) {
        self.snapshots.retain(|snapshot| listed(snapshot.window));
    }

    /// Keeps a snapshot of `window` whose elements have the handles
    /// `first`, `first + 1` and so on, and ends the life of the handles of
    /// the one it replaces.
    pub(crate) fn keep(&mut self, window: u64, first: u64, elements: Vec<Kept>) {
        self.snapshots.retain(|snapshot| snapshot.window != window);
        self.snapshots.push(Snapshot {
            window,
            first,
            elements,
        });
    }

    /// The window and element `handle` names, or None for a handle that
    /// was never given out or whose life has ended.
    pub(crate) fn find(&self, handle: u64) -> Option<(u64, &Kept)> {
        self.snapshots.iter().find_map(|snapshot| {
            let place = usize::try_from(handle.checked_sub(snapshot.first)?).ok()?;
            Some((snapshot.window, snapshot.elements.get(place)?))
        })
    }
}
