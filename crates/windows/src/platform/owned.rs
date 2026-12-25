//! The windows a listed window owns: a menu it has open, a dialog its app
//! opened from it.
//!
//! The rule: a window is owned by a listed window when it is a top-level
//! window that shows, made by the process that made the listed one, and
//! its owners, as Windows reports each (`GW_OWNER`), lead to the listed
//! window. A menu an app pops up for a right click has no such owner, and
//! Windows says which window it is open for (`above`). Nothing else
//! decides: no title, no program.
//!
//! What it takes in and leaves out was read on the agent's own desktop:
//!
//! - System Information: the menu its Help item opens and its About dialog
//!   are owned by its window, and both are of its process. Left out are
//!   two windows of the same process that no window owns (an input
//!   indicator and its overlay, on another thread), and the tooltip and
//!   the input method windows it owns, which do not show.
//! - Character Map: nothing while it rests. The list its font box drops
//!   down is a window no window owns, so it stays what it was, a part of
//!   the window's own tree.
//!
//! Windows gives the handle of a closed window to a new one, so a handle
//! `owned` gave out is good only while all of the rule still holds for
//! the window that has it, asked again at every call (`owned_still`).
//! offhand's own windows are of another process, so none is ever owned.
//!
//! UI Automation hands an owned window's elements out below its owner's
//! as well. A window `owned` named is read on its own, so its elements
//! are left out of its owner's tree from then on (`TreeReader::read`).

use std::collections::HashMap;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{RawElement, WindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GW_OWNER, GWL_STYLE, GetAncestor, GetForegroundWindow, GetWindow, GetWindowLongW,
    WINDOW_STYLE, WS_CAPTION, WS_POPUP,
};

use super::menu::thread_of;
use super::{WindowsPlatform, hwnd, number, unlisted};
use crate::combo_list;
use crate::listed::Seen;
use crate::post::{is_menu, is_wpf};
use crate::window_list;

/// How many owners up from a window its owner is looked for. A dialog of
/// a dialog of a window is two.
const OWNERS: usize = 8;

/// Each window `owned` gave a handle out for, with the listed window that
/// owned it then, both by handle.
#[derive(Default)]
pub(super) struct Given(HashMap<u64, u64>);

/// True when the owners of `window` lead to `owner`: `above` names the
/// owner of a window, or a null handle for a window that has none.
pub(crate) fn leads(window: HWND, owner: HWND, above: impl Fn(HWND) -> HWND) -> bool {
    let mut at = window;
    for _ in 0..OWNERS {
        at = above(at);
        if at.is_invalid() {
            return false;
        }
        if at == owner {
            return true;
        }
    }
    false
}

/// True when both are a window whose process Windows names, and it is one
/// process: the same id, started at the same moment.
pub(crate) fn same_maker(one: Seen, other: Seen) -> bool {
    matches!((one, other), (Seen::Owned(one), Seen::Owned(other)) if one == other)
}

/// The owner of `window`, or a null handle. A menu that an app pops up
/// itself, as for a right click, has none. A classic one is owned by the
/// window that holds the one Windows says it is open for, and one of WPF,
/// which takes the mouse while it is open, by its thread's active window.
pub(crate) fn above(window: HWND) -> HWND {
    // SAFETY: a handle that names no window makes the call fail.
    let owner = unsafe { GetWindow(window, GW_OWNER) }.unwrap_or_default();
    if !owner.is_invalid() || !(is_menu(window) || is_wpf(window)) {
        return owner;
    }
    let thread = thread_of(window).unwrap_or_default();
    let opened_for = if thread.hwndCapture == window {
        thread.hwndActive
    } else {
        thread.hwndMenuOwner
    };
    // SAFETY: a handle that names no window makes the call return null.
    unsafe { GetAncestor(opened_for, GA_ROOT) }
}

/// The rule of this module, asked of Windows right now. The process is
/// opened last, and only for a window the rest holds for.
pub(crate) fn owns(owner: HWND, window: HWND) -> bool {
    // SAFETY: a handle that names no window makes the call return null.
    let top_level = unsafe { GetAncestor(window, GA_ROOT) } == window;
    window != owner
        && top_level
        && window_list::shown(window)
        && leads(window, owner, above)
        && same_maker(
            window_list::maker(window).seen(),
            window_list::maker(owner).seen(),
        )
}

/// The windows that own `window`, nearest first, by the rule of this module
/// but for its first half: `window` and they may be hidden and never listed.
/// So the dialog of a window its app has hidden still goes with that window.
pub(super) fn owners(window: HWND) -> Vec<WindowHandle> {
    let by = window_list::maker(window).seen();
    let mut owners = Vec::new();
    let mut at = window;
    for _ in 0..OWNERS {
        at = above(at);
        if at.is_invalid() {
            break;
        }
        if same_maker(by, window_list::maker(at).seen()) {
            owners.push(WindowHandle(number(at)));
        }
    }
    owners
}

/// Which of `window` and the windows it owns has the keyboard, while
/// `front` is the window in front: that one when its owners lead to
/// `window`, whichever process made it. A picker that another program
/// shows for the app is in front with `window` too (`window_list::made`),
/// so a line must not go on in it either. In all other cases, as with no
/// window in front, `window`: the check that it is in front refuses then.
pub(crate) fn has_keyboard(window: HWND, front: HWND, above: impl Fn(HWND) -> HWND) -> HWND {
    if leads(front, window, above) {
        front
    } else {
        window
    }
}

/// `node` and everything below it, as elements that offer no press.
fn without_press(node: &mut RawElement) {
    node.capabilities.press = false;
    node.children.iter_mut().for_each(without_press);
}

impl WindowsPlatform {
    /// Fails unless `window` is still the window that was listed under
    /// its handle, or one that a listed window still owns. Every call that
    /// reads a window or acts on one asks this first.
    pub(super) fn admit(&self, window: HWND) -> Result<(), Error> {
        match self.listed_still(window) {
            Err(gone) if gone.code == ErrorCode::StaleRef && self.owned_still(window) => Ok(()),
            answer => answer,
        }
    }

    /// What `Platform::owned` answers: the windows the listed window
    /// `window` owns right now, front first, which is the order Windows
    /// lists them in. Their handles are good from here on, and those it
    /// gave out for `window` before are not, unless they are named again.
    pub(super) fn owned_by(&mut self, window: HWND) -> Result<Vec<WindowHandle>, Error> {
        self.listed_still(window)?;
        let all = window_list::top_level(self.listed_desktop());
        let all = all.map_err(|error| unlisted(&error))?;
        let owned: Vec<u64> = all
            .into_iter()
            .filter(|&other| owns(window, other))
            .map(number)
            .collect();
        let owner = number(window);
        self.given.0.retain(|_, of| *of != owner);
        self.given
            .0
            .extend(owned.iter().map(|&owned| (owned, owner)));
        Ok(owned.into_iter().map(WindowHandle).collect())
    }

    /// What `Platform::keyboard_in` answers. The keyboard is in the window
    /// in front or a control inside it. Windows is asked and never the app,
    /// so one that hangs holds nothing up. A menu and the list of a combo
    /// box take no front, so with one open the answer is their window.
    pub(super) fn keyboard_of(&self, window: HWND) -> Result<WindowHandle, Error> {
        self.admit(window)?;
        // SAFETY: the call takes no argument.
        let front = unsafe { GetForegroundWindow() };
        Ok(WindowHandle(number(has_keyboard(window, front, above))))
    }

    /// What `Platform::popup_at` answers: whether the list of a combo box in
    /// `window` is what shows at the point. No window owns such a list, and
    /// its items are in the tree of `window`. One that `owned` names is a
    /// window of its own. An app is asked only where a list shows.
    pub(super) fn list_at(&self, window: HWND, x: i32, y: i32) -> Result<bool, Error> {
        self.admit(window)?;
        let list = window_list::top_at(x, y);
        let combo = combo_list::of(list, self.timeout);
        let Some(combo) = combo.map_err(|error| self.read_error(&error))? else {
            return Ok(false);
        };
        // SAFETY: a handle that names no window makes the call return null.
        let holds_it = unsafe { GetAncestor(combo, GA_ROOT) } == window;
        Ok(holds_it && !owns(window, list))
    }

    /// True when the listed window that `window` is, or that owns it, owns
    /// a menu its app draws itself (`menu`), which may be `window`. Only a
    /// popup with no title bar is asked whether it holds one: that of a
    /// dialog is a menu to UI Automation, and so is a menu bar of WPF, which
    /// a window of tools can hold for as long as it is open.
    pub(super) fn draws_a_menu(&self, window: HWND) -> Result<bool, Error> {
        // One that will not say may be a menu, and one that closed is none.
        let unsaid = |at: &HWND| window_list::shown(*at);
        let menu = |at: &HWND| (self.reader.holds_a_menu(*at)).unwrap_or_else(|_| unsaid(at));
        Ok(self.popups(window)?.iter().any(menu))
    }

    /// The popups with no title bar that the listed window owns which
    /// `window` is, or which owns it, front first.
    pub(super) fn popups(&self, window: HWND) -> Result<Vec<HWND>, Error> {
        let listed = self.given.0.get(&number(window));
        let listed = listed.map_or(window, |owner| hwnd(WindowHandle(*owner)));
        let all = window_list::top_level(self.listed_desktop());
        let all = all.map_err(|error| unlisted(&error))?;
        // SAFETY: the call takes the handle by value, and answers 0 for one
        // that names no window.
        let style = |at| WINDOW_STYLE(unsafe { GetWindowLongW(at, GWL_STYLE) } as u32);
        let bare = |at: &HWND| style(*at) & (WS_POPUP | WS_CAPTION) == WS_POPUP;
        let owned = |at: &HWND| bare(at) && owns(listed, *at);
        Ok(all.into_iter().filter(owned).collect())
    }

    /// True when `owned` gave the handle of `window` out and the window
    /// that has it now is still owned by the listed window that owned it
    /// then, which is itself still the one that was listed.
    pub(super) fn owned_still(&self, window: HWND) -> bool {
        let owner = self.given.0.get(&number(window));
        let owner = owner.map(|owner| hwnd(WindowHandle(*owner)));
        owner.is_some_and(|owner| self.listed_still(owner).is_ok() && owns(owner, window))
    }

    /// `read`, an element of `window` and what was read below it, as this
    /// desktop has it. On the agent's own desktop the items of a menu
    /// offer no press: the press of UI Automation answers success there
    /// and does nothing, so a `click` on one is left to be posted to the
    /// menu (`post::click`). On either desktop the root of a menu's window
    /// offers the collapse that closes it (`menu`). Said of every read, a
    /// snapshot's and the one before a line acts.
    pub(super) fn as_there(&self, window: HWND, mut read: RawElement) -> RawElement {
        if is_menu(window) {
            if self.own.is_some() {
                without_press(&mut read);
            }
            super::menu::closable(&mut read);
        }
        read
    }

    /// What `Platform::snapshot` answers: the tree of `window` without
    /// what the windows `owned` named hold, each of which is read by its
    /// own handle.
    pub(super) fn read_tree(&mut self, window: HWND) -> Result<RawElement, Error> {
        self.admit(window)?;
        let skip = self.others(window);
        // What a browser's window owns is a bubble or a menu, with no page
        // to wait for, and the read of its owner has asked for the page.
        let page = !self.given.0.contains_key(&number(window));
        let tree = (self.reader).window(window, &mut self.next_handle, &skip, page);
        let tree = tree.map_err(|error| self.snapshot_error(window, &error))?;
        Ok(self.as_there(window, tree))
    }

    /// What `Platform::glance` answers: `read_tree`, but nothing is kept of
    /// it and no page is waited for.
    pub(super) fn glance_at(&mut self, window: HWND) -> Result<RawElement, Error> {
        self.admit(window)?;
        let skip = self.others(window);
        let page = !self.given.0.contains_key(&number(window));
        let tree = self.reader.glance(window, &skip, page);
        let tree = tree.map_err(|error| self.snapshot_error(window, &error))?;
        Ok(self.as_there(window, tree))
    }

    /// What `Platform::moved` answers, of the same part of `window`.
    pub(super) fn shown_moved(&mut self, window: HWND) -> Result<Option<bool>, Error> {
        self.admit(window)?;
        let skip = self.others(window);
        let moved = self.reader.moved(window, &skip);
        moved.map_err(|error| self.snapshot_error(window, &error))
    }

    /// The windows `owned` named, each of which is read by its own handle,
    /// but for `window`.
    fn others(&self, window: HWND) -> Vec<HWND> {
        let given = self.given.0.keys();
        given
            .map(|owned| hwnd(WindowHandle(*owned)))
            .filter(|owned| *owned != window)
            .collect()
    }
}
