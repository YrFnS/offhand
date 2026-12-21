//! The windows a scripted window owns: a menu it has open, a dialog. The
//! fake keeps each as a scripted window, and beside them a list of each
//! owned window after its owner, front first.

use super::FakePlatform;
use crate::platform::{RawElement, Window, WindowHandle};

impl FakePlatform {
    /// Scripts `window` and its tree as a window that `owner` owns, in
    /// front of those scripted for it before. It is read and acted on by
    /// its handle as any scripted window is, and `windows` does not list
    /// it, as a real desktop lists no dialog.
    pub fn set_owned(&mut self, owner: WindowHandle, window: Window, tree: RawElement) {
        self.owned.retain(|(_, owned)| *owned != window.handle);
        self.owned.insert(0, (owner, window.handle));
        self.set_window(window, tree);
    }

    /// Scripts `window` as one that no window owns any more, and that is
    /// still there: from now on it is a window of its own.
    pub fn disown(&mut self, window: WindowHandle) {
        self.owned.retain(|(_, owned)| *owned != window);
    }

    /// Closes the scripted window `window`, owned or not.
    pub fn close(&mut self, window: WindowHandle) {
        self.disown(window);
        self.scripted.retain(|(old, _)| old.handle != window);
    }

    /// What `Platform::owned` answers: the scripted windows `window` owns,
    /// front first. It is not one of the calls `fail_next` and `fail_after`
    /// count, so a test that counts calls counts what it did before.
    pub(super) fn owned_by(&self, window: WindowHandle) -> Vec<WindowHandle> {
        let of = self.owned.iter().filter(|(owner, _)| *owner == window);
        let there = |owned: &WindowHandle| self.tree(*owned).is_ok();
        of.map(|(_, owned)| *owned).filter(there).collect()
    }

    /// What `Platform::windows` lists: every scripted window no other owns.
    pub(super) fn listed_windows(&self) -> Vec<Window> {
        let owned = |window: &Window| self.owned.iter().any(|(_, owned)| *owned == window.handle);
        let all = self.scripted.iter().map(|(window, _)| window.clone());
        all.filter(|window| !owned(window)).collect()
    }
}
