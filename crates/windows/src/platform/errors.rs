//! The errors of a failed request to a window's app.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::ElementHandle;
use windows::Win32::Foundation::{E_ACCESSDENIED, HWND};
use windows::core::HRESULT;

use super::WindowsPlatform;
use crate::act::Failed;
use crate::tree::hung;
use crate::until_modal;

/// The error for a handle that no window's latest snapshot gave out.
pub(super) fn unknown(element: ElementHandle) -> Error {
    Error::new(
        ErrorCode::StaleRef,
        format!(
            "no element has the handle {}; take a new snapshot of its window",
            element.0
        ),
    )
}

/// The error for a failed listing of the open windows.
pub(super) fn unlisted(error: &windows::core::Error) -> Error {
    let said = error.message();
    Error::new(
        ErrorCode::Io,
        format!("Windows could not list the open windows: {said}"),
    )
}

impl WindowsPlatform {
    /// The error for a failed read of a window: it closed meanwhile, or
    /// its app did not answer as it should.
    pub(super) fn snapshot_error(&self, window: HWND, error: &windows::core::Error) -> Error {
        let gone = self.admit(window).err();
        gone.unwrap_or_else(|| self.io_error(error, "read the window"))
    }

    /// The error for an action that was not performed.
    pub(super) fn failed(&self, failed: Failed) -> Error {
        match failed {
            Failed::Element(code, why) => Error::new(code, why),
            Failed::Os(error) => self.act_error(&error),
        }
    }

    /// The error for a failed read of one element: it is gone, or its app
    /// did not answer as it should.
    pub(super) fn read_error(&self, error: &windows::core::Error) -> Error {
        use windows::Win32::UI::Accessibility::UIA_E_ELEMENTNOTAVAILABLE;
        if error.code() == HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32) {
            return Error::new(ErrorCode::StaleRef, crate::act::GONE);
        }
        self.io_error(error, "read the element")
    }

    /// The `io` error for an action that failed. One the app did not
    /// answer in time may have reached it all the same, so a caller that
    /// just asks again could do it twice.
    pub(super) fn act_error(&self, error: &windows::core::Error) -> Error {
        let mut failed = self.io_error(error, "act on the element");
        if until_modal::timed_out(error) {
            failed
                .message
                .push_str("; the action may have been done: observe before you repeat it");
        }
        failed
    }

    /// The `io` error for a failed request to a window's app. `could_not`
    /// finishes the sentence "UI Automation could not".
    pub(super) fn io_error(&self, error: &windows::core::Error, could_not: &str) -> Error {
        let message = if hung::told(error) {
            "the window is not answering Windows, which calls it hung; nothing was asked of its \
             app and nothing was sent to it"
                .to_owned()
        } else if until_modal::timed_out(error) {
            format!(
                "the window's app did not answer in time (`limits.request_millis` is {}); it may \
                 be busy or hung",
                self.timeout.as_millis()
            )
        } else if error.code() == E_ACCESSDENIED {
            "Windows denied access to the window; if its app runs as administrator, \
             run offhand as administrator too"
                .to_owned()
        } else {
            format!("UI Automation could not {could_not}: {}", error.message())
        };
        Error::new(ErrorCode::Io, message)
    }
}
