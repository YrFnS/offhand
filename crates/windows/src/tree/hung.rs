//! A window that Windows calls hung is asked nothing.
//!
//! Windows calls a window hung some 5 s after its app last took a message,
//! and says so without the app (`IsHungAppWindow`). UI Automation then
//! answers for an element of a Win32 window at once, and without the app
//! too. Measured on a button and on a text field: the element reads with
//! no name, so one that has none reads as it did; a press of it is
//! answered as done, and reaches the app when that takes messages again; a
//! set of it ends as one that the app did not answer in time, though
//! nothing went to the app. A message that gives up on a hung window fails
//! at once as well, as if its time had passed, and a read of all of the
//! window waited for the app in its first request.
//!
//! So a read of one element, the read before an action and with it the
//! action, the read of the element that has the keyboard and a read of
//! all of a window ask Windows this first, and fail with their own error.
//! It is asked about the window that the element was read under. A window
//! of another app inside that one is not asked about.

use windows::Win32::Foundation::{ERROR_APP_HANG, HWND};
use windows::Win32::UI::WindowsAndMessaging::IsHungAppWindow;
use windows::core::{Error, Result};

/// Fails for a window that Windows calls hung, and for no other: one that
/// is gone is told of by the request that follows.
pub(crate) fn awake(window: HWND) -> Result<()> {
    // SAFETY: the call takes the handle by value, whatever it names.
    if unsafe { IsHungAppWindow(window) }.as_bool() {
        return Err(ERROR_APP_HANG.to_hresult().into());
    }
    Ok(())
}

/// Whether `error` is what `awake` fails with.
pub(crate) fn told(error: &Error) -> bool {
    error.code() == ERROR_APP_HANG.to_hresult()
}
