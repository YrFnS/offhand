//! What an open menu does to a window, and how one is closed.
//!
//! A classic menu runs a loop of its own in the thread that opened it,
//! and that loop takes the keys and the mouse messages of the thread
//! whichever window they were posted to. What ran, on the agent's own
//! desktop, on System Information with its Help menu open:
//!
//! - A Down key posted to the app's window, to the text field that is a
//!   child of it, and to the menu's own window moved the menu's highlight
//!   each time; a character posted to the field left the field empty. A
//!   click posted to the tree that is a child of the window closed the
//!   menu, and a menu reads the point of a mouse message as a point of
//!   the screen, so a point of a child can be one of the menu's items.
//! - Windows says that a thread is in such a loop (`GetGUIThreadInfo`):
//!   the flag was set while the menu was open, and still set after one
//!   Escape had closed the menu's window and left the menu bar waiting for
//!   a key, with no window to show for it. So the flag is asked, and not
//!   whether a menu's window is there.
//! - Through UI Automation, with the menu open: a field was set, a box
//!   was toggled and a button was pressed, each in under 130 ms, and the
//!   menu stayed open. Collapsing the item of the menu bar answered
//!   "invalid operation".
//! - `WM_CANCELMODE` posted to the window that owns the menu closed it and
//!   ended the loop, with nothing chosen; posted to the menu's own window
//!   it did nothing, and with no menu open it did nothing either.
//!
//! So the root of a menu's window reads as expanded and offers a collapse,
//! which is that one message to its owner.
//!
//! An app can also draw a menu itself, as Windows Forms, WPF and Chromium
//! do, and then Windows says nothing of one. On Windows Forms a key posted
//! to a text field still went to the menu, Down and Enter chose from it and
//! a letter chose the item with that access key; on Edge a Down key moved
//! the highlight of the browser's menu. Such a menu is a popup the listed
//! window owns (`owned`), with no title bar, that holds an element UI
//! Automation calls a menu: the root on Windows Forms, a part further down
//! on the two others. A click on the window behind it went where it was sent.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, ElementHandle, Menu, Platform, RawElement};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{
    UIA_ControlTypePropertyId, UIA_ListItemControlTypeId, UIA_NamePropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GUI_INMENUMODE, GUI_POPUPMENUMODE, GUI_SYSTEMMENUMODE, GUITHREADINFO, GetGUIThreadInfo,
    GetWindowThreadProcessId, PostMessageW, WM_CANCELMODE,
};

use super::choose;
use super::errors::unknown;
use super::{WindowsPlatform, number};
use crate::mapping::Setting;
use crate::post::is_menu;
use crate::{cache, dates};

/// The flags Windows sets for a thread that is in a menu's loop.
const IN_A_MENU: u32 = GUI_INMENUMODE.0 | GUI_POPUPMENUMODE.0 | GUI_SYSTEMMENUMODE.0;

/// What `Platform::menu` answers of a window that is or is not a menu's
/// own (`itself`), whose thread's flags are `flags`.
pub(crate) const fn told(itself: bool, flags: u32) -> Menu {
    if itself {
        Menu::Itself
    } else if in_a_menu(flags) {
        Menu::Over
    } else {
        Menu::Closed
    }
}

/// Whether a thread whose flags are `flags` is in a menu's loop.
pub(crate) const fn in_a_menu(flags: u32) -> bool {
    flags & IN_A_MENU != 0
}

/// What Windows says right now of the thread that made `window`: the flags
/// of a menu's loop, the window a menu is open for, and the one that has
/// captured the mouse. None when it names no such thread or will not say.
pub(crate) fn thread_of(window: HWND) -> Option<GUITHREADINFO> {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the first call takes the handle by value and answers 0 for
    // one that names no window; the pointer is to `info`, which says its
    // own size and which the second call fills.
    let read = unsafe {
        let thread = GetWindowThreadProcessId(window, None);
        thread != 0 && GetGUIThreadInfo(thread, &raw mut info).is_ok()
    };
    read.then_some(info)
}

/// `read`, an element of the menu's window and what is below it, as a
/// menu that can be closed: its root reads as expanded and offers a
/// collapse (`WindowsPlatform::act_on`).
pub(super) fn closable(read: &mut RawElement) {
    if read.role == Role::Menu {
        (read.capabilities.expand, read.state.expanded) = (true, Some(true));
    }
}

impl WindowsPlatform {
    /// What `Platform::menu` answers. A thread Windows will not speak of
    /// is `io`: nothing then shows where a key or a click would go.
    pub(super) fn menu_of(&self, window: HWND) -> Result<Menu, Error> {
        self.admit(window)?;
        let thread = thread_of(window).ok_or_else(|| {
            Error::new(
                ErrorCode::Io,
                format!(
                    "Windows will not say whether a menu is open in the app of the window {}, so \
                     nothing shows where a key or a click would go",
                    number(window)
                ),
            )
        })?;
        match told(is_menu(window), thread.flags.0) {
            Menu::Closed if self.draws_a_menu(window)? => Ok(Menu::Keys),
            answer @ (Menu::Closed | Menu::Itself | Menu::Over | Menu::Keys) => Ok(answer),
        }
    }

    /// What `Platform::act` does. A collapse of the root of a menu's
    /// window closes the menu: one `WM_CANCELMODE` to the window that owns
    /// it, which chooses nothing. Every other action is UI Automation's.
    pub(super) fn act_on(
        &mut self,
        element: ElementHandle,
        action: &ElementAction,
    ) -> Result<(), Error> {
        let Some((window, _)) = self.reader.live(element) else {
            return Err(unknown(element));
        };
        self.admit(window)?;
        if matches!(action, ElementAction::Collapse)
            && is_menu(window)
            && self.element(element)?.role == Role::Menu
        {
            return close(window);
        }
        let Some((_, live)) = self.reader.live(element) else {
            return Err(unknown(element));
        };
        // Nothing was asked of the element while this is not answered. It can
        // have the time of a read of all its window, and is not waited for so long.
        let fresh = self.reader.refresh_in_time(element);
        let fresh = fresh.ok_or_else(|| unknown(element))?;
        let fresh = fresh.map_err(|error| self.read_error(&error))?;
        // An item of a list goes by its place, and `live` holds the name the
        // action was allowed for. Core compares the two too, but its last
        // look is before this one: a list that changes in between has another
        // item there, whose name would be taken for the one that was meant.
        let is_item = cache::number(&fresh, UIA_ControlTypePropertyId)
            .is_ok_and(|role| role == UIA_ListItemControlTypeId.0);
        let name = |item| cache::text(item, UIA_NamePropertyId).ok();
        if is_item
            && matches!(action, ElementAction::Press | ElementAction::Select)
            && name(live) != name(&fresh)
        {
            return Err(Error::new(ErrorCode::StaleRef, crate::act::GONE));
        }
        let acted = match (action, choose::setting(&fresh)) {
            (ElementAction::SetValue(name), Setting::Option) => self.choose(window, &fresh, name),
            (ElementAction::SetValue(name), Setting::Row) => self.reach(window, &fresh, name),
            (ElementAction::SetValue(date), Setting::PageDate) => {
                return self.set_date(window, &fresh, date);
            }
            (ElementAction::SetValue(value), Setting::Slider) => self.slide(window, &fresh, value),
            (ElementAction::SetValue(value), Setting::Range) => {
                return self.set_number(window, &fresh, value);
            }
            (ElementAction::SetValue(text), Setting::Date) => {
                match dates::set(&fresh, window, text, self.timeout) {
                    Ok(None) => return Ok(()),
                    Ok(Some(why)) => return Err(Error::new(ErrorCode::Unsupported, why)),
                    Err(error) => Err(error.into()),
                }
            }
            _ => self.perform(&fresh, window, action),
        };
        acted.map_err(|failed| self.failed(failed))
    }
}

/// Ends the menu whose window is `menu`, with nothing chosen.
fn close(menu: HWND) -> Result<(), Error> {
    // For a right click that is the control clicked, and not its window.
    let owner = thread_of(menu).unwrap_or_default().hwndMenuOwner;
    // SAFETY: the call takes its arguments by value; a handle that names
    // no window makes it fail.
    let posted = unsafe { PostMessageW(Some(owner), WM_CANCELMODE, WPARAM(0), LPARAM(0)) };
    posted.map_err(|failed| {
        Error::new(
            ErrorCode::Io,
            format!("Windows did not take the message that closes the menu: {failed}"),
        )
    })
}
