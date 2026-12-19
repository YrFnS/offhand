//! XWayland: the one X server on which offhand does not watch the keyboard.
//!
//! Under XWayland an X client is believed to see the keys and the pointer
//! only while a window of an X11 app has them: while a native Wayland
//! window has the keyboard, neither the stop key nor the person's own
//! input would be seen. That is not verified (`PLAN.md`, Open questions),
//! and safety outranks reach, so the watches on the stop key and on the
//! person's input refuse here until it is. Reading windows, apps,
//! displays and pictures is not affected.

use offhand_core::error::{Error, ErrorCode};
use x11rb::connection::RequestConnection as _;

use crate::x11::{Desktop, lost};

/// The extension an XWayland server announces and no other does.
const EXTENSION: &str = "XWAYLAND";

/// Fails with `unsupported` when `desktop` is served by XWayland.
// shortcut: an older Xwayland that does not announce this extension is
// taken for an X server; upgrade the check (the name of the server's
// vendor, say) when someone runs one that is not told by it.
pub(crate) fn refuse(desktop: &Desktop) -> Result<(), Error> {
    let announced = desktop.conn().extension_information(EXTENSION);
    refusal(announced.map_err(lost)?.is_some())
}

/// The answer for a server that is XWayland or is not.
pub(crate) fn refusal(is_xwayland: bool) -> Result<(), Error> {
    if !is_xwayland {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Unsupported,
        "this X server is XWayland, where an X client is believed to see the keyboard and the \
         pointer only while an X11 window has them, so offhand could miss the stop key or the \
         person's own input while a Wayland window has the keyboard; until that is checked it \
         watches neither and posts no input here; log in to an X11 session instead",
    ))
}
