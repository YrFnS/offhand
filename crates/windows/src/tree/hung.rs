//! A window that Windows calls hung is asked nothing and sent nothing.
//!
//! Windows calls a window hung some 5 s after its thread last took a
//! message, and says so without the app (`IsHungAppWindow`). UI Automation
//! then answers for an element of a Win32 window at once, and without the
//! app too. Measured on a button and on a text field: the element reads
//! with no name, so one that has none reads as it did; a press of it is
//! answered as done, and reaches the app when that takes messages again; a
//! set of it ends as one that the app did not answer in time, though
//! nothing went to the app. A message that gives up on a hung window fails
//! at once as well, as if its time had passed, and a read of all of the
//! window waited for the app in its first request. A message that is posted
//! waits in the queue, and the app acts on it when it takes messages again.
//!
//! A window inside another can hang alone, when another thread of the app
//! made it: Windows then calls that window hung and every window inside
//! it, and not the window they are in. Its elements read with no name in
//! the same way, alone and in a read of all of the window.
//!
//! So Windows is asked first, about the window a call is for and about the
//! window inside it that the call would reach: the window an element is, or
//! the nearest above it, as the read of all of the window last showed it;
//! the window that has the keyboard, for the element that has it, and the
//! one at the point, for what is at a point, when it is inside. One that is
//! hung fails the call with an error of its own. Input is not posted to one
//! either (`post`), but the moves and the release of a drag whose button is
//! down: that button comes up.
//!
//! A read of all of a window fails for a hung window, and so do a read of
//! what moved in it and a picture of it. For a hung window inside, the read
//! lists one element in its place and nothing below it (`unread`), so the
//! rest of the window is read and acted on as ever, and a read of that
//! element or an action on it says why. Each question is one call that no
//! app answers, of 0.4 µs. What a page shows has no window of its own, so a
//! page that hangs in a browser that answers is not told of.

use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::{ERROR_APP_HANG, HWND};
use windows::Win32::UI::WindowsAndMessaging::{IsChild, IsHungAppWindow};
use windows::core::{Error, HRESULT, Result};

use crate::window_list;

/// What a call fails with for a window that Windows calls hung.
const HUNG: HRESULT = ERROR_APP_HANG.to_hresult();
/// The same for a window inside the one the call is for. No call of
/// Windows fails with it: the bit of a program's own codes is set.
const INSIDE: HRESULT = HRESULT(HUNG.0 | 0x2000_0000);

fn hung(window: HWND) -> bool {
    // SAFETY: the call takes the handle by value, whatever it names.
    unsafe { IsHungAppWindow(window) }.as_bool()
}

/// Fails for a window that Windows calls hung, and for no other: one that
/// is gone is told of by the request that follows.
pub(crate) fn awake(window: HWND) -> Result<()> {
    if hung(window) {
        return Err(HUNG.into());
    }
    Ok(())
}

/// `awake` for `inner`, a window inside the one a call is for, or none.
pub(crate) fn awake_inside(inner: HWND) -> Result<()> {
    if hung(inner) {
        return Err(INSIDE.into());
    }
    Ok(())
}

/// `awake_inside` for `inner` when it is a window inside `window`, and no
/// failure for any other: the one at a point or with the keyboard can be
/// another window's.
pub(crate) fn awake_within(window: HWND, inner: HWND) -> Result<()> {
    // SAFETY: the call takes both handles by value, whatever they name.
    if unsafe { IsChild(window, inner) }.as_bool() {
        return awake_inside(inner);
    }
    Ok(())
}

/// What a read of all of a window lists for `inner`, a window inside it
/// that Windows calls hung, in place of its element and of all below it:
/// its title and its place as Windows holds them, with nothing to act on,
/// and the mark of a text that was not read. None for a window that is not
/// hung, and for `above`, the nearest window above, which the read of what
/// is above answered for.
pub(super) fn unread(handle: ElementHandle, (inner, above): (HWND, HWND)) -> Option<RawElement> {
    if inner == above || !hung(inner) {
        return None;
    }
    let mut unread = RawElement::new(handle, Role::Group, window_list::title(inner));
    unread.state.enabled = false;
    unread.state.text_unread = true;
    let place = window_list::bounds(inner);
    unread.bounds = Some(place).filter(|place| place.width > 0 && place.height > 0);
    Some(unread)
}

/// The `io` error for what a function of this module failed with, and
/// None for any other.
pub(crate) fn said(error: &Error) -> Option<offhand_core::error::Error> {
    let which = match error.code() {
        HUNG => "the window",
        INSIDE => "a window inside the window",
        _ => return None,
    };
    let said = format!(
        "{which} is not answering Windows, which calls it hung; nothing was asked of its app \
         and nothing was sent to it"
    );
    Some(offhand_core::error::Error::new(ErrorCode::Io, said))
}
