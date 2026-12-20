//! What acting on this X server needs, for `offhand doctor`: the extension
//! that posts input, the one that tells the person's input from offhand's
//! own, the watch on the stop key and the window manager's window list.
//! Every probe only asks: nothing is posted, grabbed or kept, and the
//! stop-key watch it starts ends with the probe.

use std::time::Duration;

use offhand_core::actions::Key;
use offhand_core::error::{Error, ErrorCode};
use x11rb::errors::ConnectionError;
use x11rb::protocol::xinput::ConnectionExt as _;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::protocol::xtest::ConnectionExt as _;

use crate::watch::Watch;
use crate::x11::{Desktop, NoDisplay, lost};
use crate::xwayland;

/// What was found of the X server of `DISPLAY` for acting. Each `Err`
/// holds the words of the failure.
pub struct Acting {
    /// Whether the server is XWayland, where drive mode is refused.
    pub xwayland: bool,
    /// XTEST answers: drive mode can post input.
    pub xtest: Result<(), String>,
    /// XInput 2.1 or later answers. None on XWayland, where it is not asked.
    pub xinput: Option<Result<(), String>>,
    /// The watch on the stop key starts. None on XWayland.
    pub stop_key: Option<Result<(), String>>,
    /// The window manager publishes a window list.
    pub windows: Result<(), String>,
}

/// Asks the X server `DISPLAY` names, waiting for it no longer than
/// `request` at a time, what acting needs. `stop_key` is the key whose
/// watch is tried.
pub fn acting(request: Duration, stop_key: Result<Key, Error>) -> Result<Acting, NoDisplay> {
    let desktop = Desktop::open(request)?;
    let xwayland = match xwayland::refuse(&desktop) {
        Ok(()) => false,
        Err(error) => error.code == ErrorCode::Unsupported,
    };
    let words = |error: Error| error.message;
    Ok(Acting {
        xwayland,
        xtest: xtest(&desktop).map_err(words),
        xinput: (!xwayland).then(|| xinput(&desktop).map_err(words)),
        stop_key: (!xwayland).then(|| {
            // Dropping the watch ends its thread and its connection.
            stop_key
                .and_then(|key| Watch::start(key, request))
                .map(drop)
                .map_err(words)
        }),
        windows: windows(&desktop).map_err(words),
    })
}

fn xtest(desktop: &Desktop) -> Result<(), Error> {
    let asked = desktop.conn().xtest_get_version(2, 2);
    let none = |error| {
        if !matches!(error, ConnectionError::UnsupportedExtension) {
            return lost(error);
        }
        Error::new(
            ErrorCode::Unsupported,
            "this X server has no XTEST extension, so offhand cannot post input to it",
        )
    };
    asked.map_err(none)?.reply().map(drop).map_err(lost)
}

fn xinput(desktop: &Desktop) -> Result<(), Error> {
    let asked = desktop.conn().xinput_xi_query_version(2, 1);
    let none = |error| {
        if !matches!(error, ConnectionError::UnsupportedExtension) {
            return lost(error);
        }
        Error::new(
            ErrorCode::Unsupported,
            "this X server has no XInput extension, so offhand cannot tell the person's mouse \
             and keyboard from its own input",
        )
    };
    let version = asked.map_err(none)?.reply().map_err(lost)?;
    if (version.major_version, version.minor_version) < (2, 1) {
        return Err(Error::new(
            ErrorCode::Unsupported,
            format!(
                "this X server has XInput {}.{} and offhand needs 2.1 or later",
                version.major_version, version.minor_version
            ),
        ));
    }
    Ok(())
}

/// Whether a window manager runs and publishes the list of its windows.
fn windows(desktop: &Desktop) -> Result<(), Error> {
    let conn = desktop.conn();
    let check = conn
        .intern_atom(true, b"_NET_SUPPORTING_WM_CHECK")
        .map_err(lost)?
        .reply()
        .map_err(lost)?
        .atom;
    let named = if check == x11rb::NONE {
        None
    } else {
        desktop.property(desktop.root, check, 1)?
    };
    if named.is_none_or(|named| named.type_ == x11rb::NONE) {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "no window manager that names itself (_NET_SUPPORTING_WM_CHECK) runs on this X server",
        ));
    }
    let list = desktop.property(desktop.root, desktop.atoms._NET_CLIENT_LIST, 1)?;
    if list.is_none_or(|list| list.type_ == x11rb::NONE) {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "this desktop's window manager publishes no list of its windows (_NET_CLIENT_LIST)",
        ));
    }
    Ok(())
}
