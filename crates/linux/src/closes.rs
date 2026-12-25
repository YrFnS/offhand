//! Asking a window to close, as a window manager does when the person
//! presses the button in its corner: ICCCM's `WM_DELETE_WINDOW`, sent to the
//! window itself, so it needs no window manager. The app decides what it
//! does about it. A window that takes no such message is only ever closed by
//! cutting its app off from the server, which ends the app with whatever was
//! not saved, so that is `unsupported` and nothing is done.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::WindowHandle;
use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt as _, EventMask};

use crate::platform::gone;
use crate::x11::{Desktop, lost, there};

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        WM_PROTOCOLS,
        WM_DELETE_WINDOW,
    }
}

/// The most messages of this kind a window is read to take.
const PROTOCOLS: u32 = 32;

/// Asks `window`, which the platform has admitted, and returns once the
/// server has passed that on.
pub(crate) fn ask(desktop: &Desktop, window: WindowHandle) -> Result<(), Error> {
    let gone = || gone(window.0);
    let id = u32::try_from(window.0).map_err(|_| gone())?;
    let conn = desktop.conn();
    let atoms = Atoms::new(conn).map_err(lost)?.reply().map_err(lost)?;
    let takes = desktop.property(id, atoms.WM_PROTOCOLS, PROTOCOLS)?;
    let takes = takes.ok_or_else(gone)?;
    let mut takes = takes.value32().into_iter().flatten();
    if !takes.any(|protocol| protocol == atoms.WM_DELETE_WINDOW) {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "the window takes no request to close (WM_DELETE_WINDOW), so only ending its app by \
             force would, and what is not saved would be lost. Nothing was done",
        ));
    }
    let data = [atoms.WM_DELETE_WINDOW, x11rb::CURRENT_TIME, 0, 0, 0];
    let event = ClientMessageEvent::new(32, id, atoms.WM_PROTOCOLS, data);
    let sent = conn.send_event(false, id, EventMask::NO_EVENT, event);
    there(sent.map_err(lost)?.check())?.ok_or_else(gone)
}
