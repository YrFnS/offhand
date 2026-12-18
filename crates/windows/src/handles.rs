//! What stands behind the element handles of each window's latest snapshot.

/// One snapshot's elements, in handle order starting at `first`.
struct Snapshot<W, T> {
    window: W,
    first: u64,
    elements: Vec<T>,
}

/// Resolves a handle to the element it was given out for. It holds one
/// snapshot per window, so memory grows with the windows read, not with the
/// snapshots taken.
pub(crate) struct Handles<W, T> {
    snapshots: Vec<Snapshot<W, T>>,
}

impl<W: Copy, T> Handles<W, T> {
    pub(crate) fn new() -> Self {
        Self {
            snapshots: Vec::new(),
        }
    }

    /// Ends the life of the handles of every window `gone` is true for, and
    /// frees their elements.
    pub(crate) fn forget(&mut self, gone: impl Fn(W) -> bool) {
        self.snapshots.retain(|snapshot| !gone(snapshot.window));
    }

    /// Keeps a snapshot of `window` whose elements have the handles
    /// `first`, `first + 1` and so on.
    pub(crate) fn keep(&mut self, window: W, first: u64, elements: Vec<T>) {
        self.snapshots.push(Snapshot {
            window,
            first,
            elements,
        });
    }

    /// The window and element `handle` names, or None for a handle that was
    /// never given out or whose life has ended.
    pub(crate) fn find(&self, handle: u64) -> Option<(W, &T)> {
        self.snapshots.iter().find_map(|snapshot| {
            let place = usize::try_from(handle.checked_sub(snapshot.first)?).ok()?;
            Some((snapshot.window, snapshot.elements.get(place)?))
        })
    }
}
