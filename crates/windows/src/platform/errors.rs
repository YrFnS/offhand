//! The errors of a failed request to a window's app.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::ElementHandle;
use windows::Win32::Foundation::{E_ACCESSDENIED, HWND};
use windows::Win32::UI::Accessibility::UIA_E_TIMEOUT;
use windows::core::HRESULT;

use super::WindowsPlatform;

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

impl WindowsPlatform {
    /// The error for a failed read of a window: it closed meanwhile, or
    /// its app did not answer as it should.
    pub(super) fn snapshot_error(&self, window: HWND, error: &windows::core::Error) -> Error {
        let gone = self.admit(window).err();
        gone.unwrap_or_else(|| self.io_error(error, "read the window"))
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

    /// The `io` error for a failed request to a window's app. `could_not`
    /// finishes the sentence "UI Automation could not".
    pub(super) fn io_error(&self, error: &windows::core::Error, could_not: &str) -> Error {
        let message = if error.code() == HRESULT(UIA_E_TIMEOUT as i32) {
            format!(
                "the window's app did not answer within {} ms; it may be busy or hung",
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
