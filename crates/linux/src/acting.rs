//! What acting on this X server needs, for `offhand doctor`: the extension
//! that posts input, the one that tells the person's input from offhand's
//! own, the watch on the stop key and the window manager's window list. What
//! pictures need is asked with them.
//! Every probe only asks: nothing is posted, grabbed or kept, and the
//! stop-key watch it starts ends with the probe.

use std::time::Duration;

use offhand_core::actions::Key;
use offhand_core::error::{Error, ErrorCode};
use x11rb::connection::RequestConnection as _;
use x11rb::errors::{ConnectionError, ReplyError};
use x11rb::protocol::xinput::ConnectionExt as _;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::protocol::xtest::ConnectionExt as _;

use crate::capture;
use crate::watch::Watch;
use crate::x11::{Desktop, NoDisplay, lost};

/// The extension an XWayland server announces and no other does.
const XWAYLAND: &str = "XWAYLAND";

/// What was found of the X server of `DISPLAY` for acting. Each `Err`
/// holds the words of the failure. A probe that drive mode does not get
/// to, because the server is XWayland or could not be told from it, is
/// None.
pub struct Acting {
    /// Whether the server is XWayland, where drive mode is refused.
    pub xwayland: Result<bool, String>,
    /// XTEST answers: drive mode can post input.
    pub xtest: Option<Result<(), String>>,
    /// XInput 2.1 or later answers.
    pub xinput: Option<Result<(), String>>,
    /// The stop key is in the layout and the server answered a look at the
    /// keyboard, as the watch makes it.
    pub stop_key: Option<Result<(), String>>,
    /// The window manager publishes a window list.
    pub windows: Result<(), String>,
    /// Pictures can be taken, and whether a compositing manager runs, so
    /// that a window that another one covers has one too.
    pub pictures: Result<bool, String>,
}

/// Asks the X server `DISPLAY` names, waiting for it no longer than
/// `request` at a time, what acting needs. `stop_key` is the key whose
/// watch is tried.
pub fn acting(request: Duration, stop_key: Result<Key, Error>) -> Result<Acting, NoDisplay> {
    let desktop = Desktop::open(request)?;
    Ok(probe(&desktop, request, stop_key, XWAYLAND))
}

/// `acting` on `desktop`, where the server is XWayland if it announces the
/// extension `xwayland`.
pub(crate) fn probe(
    desktop: &Desktop,
    request: Duration,
    stop_key: Result<Key, Error>,
    xwayland: &'static str,
) -> Acting {
    let words = |error: Error| error.message;
    let xwayland = is_xwayland(desktop, xwayland);
    // Only on a server that is known not to be XWayland does drive mode
    // get its checks.
    let drive = xwayland == Ok(false);
    Acting {
        xwayland,
        xtest: drive.then(|| xtest(desktop).map_err(words)),
        xinput: drive.then(|| xinput(desktop).map_err(words)),
        stop_key: drive.then(|| stop(desktop, stop_key, request).map_err(words)),
        windows: windows(desktop).map_err(words),
        pictures: capture::possible(desktop).map_err(words),
    }
}

/// Whether the server announces the extension `name`; the words of the
/// failure where it could not be asked.
fn is_xwayland(desktop: &Desktop, name: &'static str) -> Result<bool, String> {
    let announced = desktop.conn().extension_information(name);
    announced
        .map(|found| found.is_some())
        .map_err(|error| lost(error).message)
}

/// The answer to a request of the extension `name`: `unsupported` where
/// the server has none, `io` where the connection broke or the server
/// answered with an error.
pub(crate) fn answered<T>(
    sent: Result<Result<T, ReplyError>, ConnectionError>,
    missing: &str,
) -> Result<T, Error> {
    match sent {
        Err(ConnectionError::UnsupportedExtension) => {
            Err(Error::new(ErrorCode::Unsupported, missing))
        }
        Err(error) => Err(lost(error)),
        Ok(Err(error)) => Err(lost(error)),
        Ok(Ok(reply)) => Ok(reply),
    }
}

fn xtest(desktop: &Desktop) -> Result<(), Error> {
    let sent = desktop
        .conn()
        .xtest_get_version(2, 2)
        .map(|cookie| cookie.reply());
    let missing = "this X server has no XTEST extension, so offhand cannot post input to it";
    answered(sent, missing).map(drop)
}

fn xinput(desktop: &Desktop) -> Result<(), Error> {
    let sent = desktop
        .conn()
        .xinput_xi_query_version(2, 1)
        .map(|cookie| cookie.reply());
    let missing = "this X server has no XInput extension, so offhand cannot tell the person's \
                   mouse and keyboard from its own input";
    let version = answered(sent, missing)?;
    at_least_2_1(version.major_version, version.minor_version)
}

/// Raw input events carry their device from XInput 2.1.
pub(crate) fn at_least_2_1(major: u16, minor: u16) -> Result<(), Error> {
    if (major, minor) < (2, 1) {
        return Err(Error::new(
            ErrorCode::Unsupported,
            format!("this X server has XInput {major}.{minor} and offhand needs 2.1 or later"),
        ));
    }
    Ok(())
}

/// The stop key is in the layout (the watch starts) and the server answers
/// the look at the keyboard that the watch makes. The watch ends with this.
fn stop(desktop: &Desktop, key: Result<Key, Error>, request: Duration) -> Result<(), Error> {
    let _watch = Watch::start(key?, request)?;
    let asked = desktop.conn().query_keymap().map_err(lost)?;
    asked.reply().map(drop).map_err(lost)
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
