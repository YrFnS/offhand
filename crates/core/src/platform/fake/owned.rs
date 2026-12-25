//! The windows a scripted window owns: a menu it has open, a dialog. The
//! fake keeps each as a scripted window, and beside them a list of each
//! owned window after its owner, front first.
//!
//! An owned window scripted as a menu takes what every other window is
//! sent for as long as it is there (`Platform::menu`), as the menu of a
//! real app does, or only the keys (`set_drawn_menu`). The fake has one app.

use super::FakePlatform;
use crate::platform::{Menu, RawElement, Window, WindowHandle};

/// The scripted windows that are menus, and how many more times
/// `Platform::menu` answers that none is open yet.
#[derive(Debug, Default)]
pub(super) struct Menus {
    open: Vec<WindowHandle>,
    /// Those that the app draws itself.
    drawn: Vec<WindowHandle>,
    late: usize,
}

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

    /// As `set_owned`, for a window that is an open menu.
    pub fn set_menu(&mut self, owner: WindowHandle, window: Window, tree: RawElement) {
        self.menus.open.push(window.handle);
        self.set_owned(owner, window, tree);
    }

    /// As `set_owned`, for an open menu that the app draws itself.
    pub fn set_drawn_menu(&mut self, owner: WindowHandle, window: Window, tree: RawElement) {
        self.menus.drawn.push(window.handle);
        self.set_owned(owner, window, tree);
    }

    /// Scripts a menu that is about to open: the next `asks` answers of
    /// `Platform::menu` say that none is open, whatever is scripted.
    pub const fn open_menus_after(&mut self, asks: usize) {
        self.menus.late = asks;
    }

    /// What `Platform::menu` answers. Like `owned`, it is not one of the
    /// calls `fail_next` and `fail_after` count.
    pub(super) fn menu_now(&mut self, window: WindowHandle) -> Menu {
        if self.menus.late > 0 {
            self.menus.late -= 1;
            return Menu::Closed;
        }
        let there = |menu: &&WindowHandle| self.tree(**menu).is_ok();
        if self.menus.drawn.iter().any(|menu| there(&menu)) {
            Menu::Keys
        } else if self.menus.open.iter().find(there).is_none() {
            Menu::Closed
        } else if self.menus.open.contains(&window) {
            Menu::Itself
        } else {
            Menu::Over
        }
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
    /// count, so a test that counts calls counts what it did before. A hidden
    /// one is not listed, and what it owns is not told.
    pub(super) fn owned_by(&self, window: WindowHandle) -> Vec<WindowHandle> {
        let told = |owner| owner == window && !self.hidden.contains(&owner);
        let of = self.owned.iter().filter(|(owner, _)| told(*owner));
        let there = |owned: &WindowHandle| self.tree(*owned).is_ok();
        of.map(|(_, owned)| *owned).filter(there).collect()
    }

    /// Hides the scripted window `window`: it is there and owns what it
    /// owned, and from now on it is neither listed nor read.
    pub fn hide(&mut self, window: WindowHandle) {
        self.scripted.retain(|(old, _)| old.handle != window);
        // What it owned is listed now, as a window that nothing shown owns.
        self.hidden.push(window);
    }

    /// What `Platform::owners` answers, of hidden windows too.
    pub(super) fn owners_of(&self, window: WindowHandle) -> Vec<WindowHandle> {
        let above = |of: &WindowHandle| {
            let mut owned = self.owned.iter();
            owned.find(|(_, owned)| owned == of).map(|(by, _)| *by)
        };
        std::iter::successors(above(&window), above).collect()
    }

    /// What `Platform::windows` lists: every scripted window no other owns.
    pub(super) fn listed_windows(&self) -> Vec<Window> {
        let owned = |window: &Window| {
            let mut owned = self.owned.iter();
            owned.any(|(by, owned)| *owned == window.handle && !self.hidden.contains(by))
        };
        let all = self.scripted.iter().map(|(window, _)| window.clone());
        all.filter(|window| !owned(window)).collect()
    }
}
