//! The errors of the platform's own making: a method that waits for a
//! later version, and a handle that names nothing.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::ElementHandle;

/// The error of a method that waits for a later version.
pub(super) fn not_yet(what: &str) -> Error {
    Error::new(
        ErrorCode::Unsupported,
        format!(
            "offhand cannot {what} on Linux yet; it lists windows, apps and displays there, \
             reads a window's elements, one element of it and the one that has the keyboard, \
             acts on an element through accessibility, takes a picture of a window or a display, \
             posts mouse and key input and watches the stop key"
        ),
    )
}

/// The error for an element handle no snapshot gave out, or one whose life
/// has ended.
pub(super) fn unknown(element: ElementHandle) -> Error {
    Error::new(
        ErrorCode::StaleRef,
        format!(
            "no snapshot gave out the element handle {}, or it is of an earlier snapshot of its \
             window; observe the window again",
            element.0
        ),
    )
}

/// The error for a handle no window has.
pub(crate) fn gone(handle: u64) -> Error {
    Error::new(
        ErrorCode::StaleRef,
        format!("no window has the handle {handle}; list the windows again"),
    )
}
