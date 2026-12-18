//! The connection to the X server, and the reads the listings share. Every
//! request only reads, and the server answers each from what it holds
//! itself, so a hung app cannot stall one.

use std::env;
use std::fmt::Display;

use offhand_core::error::{Error, ErrorCode};
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, GetPropertyReply, Window};
use x11rb::rust_connection::RustConnection;

x11rb::atom_manager! {
    /// The names the listings ask the server about.
    pub(crate) Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        UTF8_STRING,
        _NET_WM_NAME,
        _NET_WM_PID,
    }
}

/// Why there is no X server to ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoDisplay {
    /// `DISPLAY` names a display, and no X server took the connection
    /// there. `error` holds the words of the failure.
    Refused { display: String, error: String },
    /// `DISPLAY` names no display and `WAYLAND_DISPLAY` names one: a
    /// Wayland session that runs no X server for X11 apps.
    WaylandOnly,
    /// Neither names a display: no desktop session.
    NoSession,
}

impl From<NoDisplay> for Error {
    fn from(absent: NoDisplay) -> Self {
        match absent {
            NoDisplay::Refused { display, error } => Self::new(
                ErrorCode::Io,
                format!("no X server took a connection at DISPLAY={display}: {error}"),
            ),
            NoDisplay::WaylandOnly => Self::new(
                ErrorCode::Unsupported,
                "offhand needs an X11 display, and this Wayland session names none in DISPLAY; \
                 log in to an X11 session instead",
            ),
            // The words of an OS that has no platform: the binary's tests
            // hold every computer without a screen to them.
            NoDisplay::NoSession => Self::new(
                ErrorCode::Unsupported,
                "offhand cannot read the screen on this OS yet",
            ),
        }
    }
}

/// The display `DISPLAY` names, when an X server answers there. It asks
/// the server for nothing but the connection. `offhand doctor` reports it.
pub fn display_server() -> Result<String, NoDisplay> {
    Desktop::connect().map(|desktop| desktop.display)
}

/// The `io` error for a connection that broke.
pub(crate) fn lost(error: impl Display) -> Error {
    Error::new(
        ErrorCode::Io,
        format!("the X server stopped answering: {error}"),
    )
}

/// The server's answer to a read of one window, or None when the window
/// is gone: the server answers such a read with an error for nothing else.
pub(crate) fn there<T>(reply: Result<T, ReplyError>) -> Result<Option<T>, Error> {
    match reply {
        Ok(reply) => Ok(Some(reply)),
        Err(ReplyError::X11Error(_)) => Ok(None),
        Err(ReplyError::ConnectionError(error)) => Err(lost(error)),
    }
}

/// One screen of an X server.
pub(crate) struct Desktop {
    conn: RustConnection,
    pub(crate) root: Window,
    pub(crate) atoms: Atoms,
    /// What `DISPLAY` named.
    display: String,
}

impl Desktop {
    /// Connects to the display the environment names.
    pub(crate) fn connect() -> Result<Self, NoDisplay> {
        let named = |variable| env::var(variable).ok();
        Self::connect_to(
            named("DISPLAY").as_deref(),
            named("WAYLAND_DISPLAY").is_some(),
        )
    }

    /// Connects to `display`, as `DISPLAY` spells one. `wayland` says
    /// whether the session names a Wayland display.
    pub(crate) fn connect_to(display: Option<&str>, wayland: bool) -> Result<Self, NoDisplay> {
        let Some(display) = display.filter(|display| !display.is_empty()) else {
            return Err(if wayland {
                NoDisplay::WaylandOnly
            } else {
                NoDisplay::NoSession
            });
        };
        let refused = |error: String| NoDisplay::Refused {
            display: display.to_owned(),
            error,
        };
        // x11rb adds 6000 to a display's number to get its TCP port, and
        // panics when the sum is past the last port.
        let parsed = x11rb::reexports::x11rb_protocol::parse_display::parse_display(Some(display));
        let number = parsed.map_err(|error| refused(error.to_string()))?.display;
        if number > u16::MAX - 6000 {
            return Err(refused(format!("no display has the number {number}")));
        }
        let (conn, screen) =
            x11rb::connect(Some(display)).map_err(|error| refused(error.to_string()))?;
        let root = conn.setup().roots.get(screen).map(|screen| screen.root);
        let root = root.ok_or_else(|| refused(format!("it has no screen {screen}")))?;
        let atoms = Atoms::new(&conn)
            .map_err(|error| refused(error.to_string()))?
            .reply()
            .map_err(|error| refused(error.to_string()))?;
        Ok(Self {
            conn,
            root,
            atoms,
            display: display.to_owned(),
        })
    }

    pub(crate) const fn conn(&self) -> &RustConnection {
        &self.conn
    }

    /// The property `property` of `window`, at most `longs` times four
    /// bytes of it, whatever its type. None when the window is gone; a
    /// window that has no such property answers with an empty value.
    pub(crate) fn property(
        &self,
        window: Window,
        property: Atom,
        longs: u32,
    ) -> Result<Option<GetPropertyReply>, Error> {
        let asked = self
            .conn
            .get_property(false, window, property, AtomEnum::ANY, 0, longs);
        there(asked.map_err(lost)?.reply())
    }
}
