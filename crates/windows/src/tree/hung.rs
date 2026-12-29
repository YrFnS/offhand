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
//! one at the point, for what is at a point, when it is inside; every window
//! inside that shows, for a read of all of the window, of what moved in it
//! and for a picture of it. One that is hung fails the call with an error of
//! its own. Input is not posted to one either (`post`), but the moves and
//! the release of a drag whose button is down: that button comes up.
//!
//! Each question is one call that no app answers: all of them for the 254
//! windows of a desktop took 77 µs. What a page shows has no window of
//! its own, so a page that hangs in a browser that answers is not told of.

use offhand_core::error::ErrorCode;
use windows::Win32::Foundation::{ERROR_APP_HANG, HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, IsChild, IsHungAppWindow, IsWindowVisible,
};
use windows::core::{BOOL, Error, HRESULT, Result};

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

/// `awake`, and `awake_inside` for every window inside `window` that shows:
/// one question to Windows for each, and none to an app.
pub(crate) fn all_awake(window: HWND) -> Result<()> {
    unsafe extern "system" fn ask(inner: HWND, any: LPARAM) -> BOOL {
        // SAFETY: the first call takes the handle by value; `any` is the
        // pointer `all_awake` gave `EnumChildWindows`, which calls back only
        // on that thread and before it returns.
        let one = unsafe { IsWindowVisible(inner) }.as_bool() && hung(inner);
        if one {
            // SAFETY: as above.
            unsafe { *(any.0 as *mut bool) = true };
        }
        // No more are asked about once one is hung.
        (!one).into()
    }

    awake(window)?;
    let mut any = false;
    // SAFETY: `ask` turns the parameter back into `any`, which outlives the
    // call.
    _ = unsafe { EnumChildWindows(Some(window), Some(ask), LPARAM(&raw mut any as isize)) };
    if any {
        return Err(INSIDE.into());
    }
    Ok(())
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
