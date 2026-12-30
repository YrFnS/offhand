//! The connection to the X server, and the reads the listings share. Every
//! request only reads, and the server answers each from what it holds
//! itself, so a hung app cannot stall one.
//!
//! The server is one of this computer, reached through its Unix socket
//! (`local`): a `DISPLAY` that names a host is refused, and nothing here
//! opens a network connection. No wait for the server is longer than the
//! limit the caller sets, `limits.request_millis`, and `Desktop::within`
//! puts one on what needs many of them.

use std::ffi::OsStr;
use std::fmt::Display;
use std::path::Path;
use std::time::Duration;
use std::{env, fs};

use offhand_core::config::Drive;
use offhand_core::error::{Error, ErrorCode};
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, GetPropertyReply, Window};
use x11rb::reexports::x11rb_protocol::xauth::{Family, get_auth};
use x11rb::rust_connection::RustConnection;

use crate::display_name::{self, Named, Unnamed};
use crate::local::Local;
use crate::over::{Over, Within};

x11rb::atom_manager! {
    /// The names the listings ask the server about.
    pub(crate) Atoms: AtomsCookie {
        AT_SPI_BUS,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_FRAME_EXTENTS,
        UTF8_STRING,
        _NET_WM_NAME,
        _NET_WM_PID,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_COMBO,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
    }
}

/// Why there is no X server to ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoDisplay {
    /// `DISPLAY` names a display, and no X server took the connection
    /// there. `error` holds the words of the failure.
    Refused { display: String, error: String },
    /// `DISPLAY` names a host. Its display is one to reach over the
    /// network, and offhand opens no network connection, so none was
    /// tried.
    NotLocal { display: String },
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
            NoDisplay::NotLocal { display } => Self::new(
                ErrorCode::Unsupported,
                format!(
                    "offhand uses local displays only, and DISPLAY={display} names a host; \
                     it opens no network connection"
                ),
            ),
            NoDisplay::WaylandOnly => Self::new(
                ErrorCode::Unsupported,
                "offhand needs an X11 display, and this Wayland session names none in DISPLAY; \
                 log in to an X11 session instead",
            ),
            // The code of an OS that has no platform, with this OS's reason.
            NoDisplay::NoSession => Self::new(
                ErrorCode::Unsupported,
                "no X11 display was found: DISPLAY is not set; run offhand inside an X11 desktop \
                 session",
            ),
        }
    }
}

/// The display `DISPLAY` names, when an X server answers there. It asks
/// the server for nothing but the connection, and waits for it no longer
/// than `limit` at a time. `offhand doctor` reports it.
pub fn display_server(limit: Duration) -> Result<String, NoDisplay> {
    Desktop::open(limit).map(|desktop| desktop.display)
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

/// The key this user holds for the display `number` of this computer, as
/// the file `XAUTHORITY` names keeps it, with the name of its kind. Both
/// empty when there is none: the server then goes by who connects.
fn key(number: u16) -> (Vec<u8>, Vec<u8>) {
    // The file lists a local display under the name of this computer.
    let host = fs::read("/proc/sys/kernel/hostname").unwrap_or_default();
    let held = get_auth(Family::LOCAL, host.trim_ascii_end(), number);
    held.ok().flatten().unwrap_or_default()
}

/// One screen of an X server.
pub(crate) struct Desktop {
    conn: RustConnection<Local>,
    pub(crate) root: Window,
    pub(crate) atoms: Atoms,
    over: Over,
    /// What `DISPLAY` named, and the number in it.
    display: String,
    pub(crate) number: u16,
    /// How long a button that is pressed over this connection stays down
    /// before anything else is posted (`input::post`): the setting
    /// `drive.button_down_millis`, and its default until it is set.
    pub(crate) button_down: Duration,
}

impl Desktop {
    /// Opens the display the environment names. No wait for its server,
    /// now or in a later request, is longer than `limit`.
    pub(crate) fn open(limit: Duration) -> Result<Self, NoDisplay> {
        let wayland = env::var_os("WAYLAND_DISPLAY").is_some();
        Self::connect_as(env::var_os("DISPLAY").as_deref(), wayland, limit)
    }

    /// Connects to `display`, as the environment holds `DISPLAY`: bytes
    /// that need not be text. One that is not text names no display that
    /// can be told, and it is set all the same, so it is refused by name.
    pub(crate) fn connect_as(
        display: Option<&OsStr>,
        wayland: bool,
        limit: Duration,
    ) -> Result<Self, NoDisplay> {
        match display.map(|display| display.to_str().ok_or(display)) {
            Some(Err(bytes)) => Err(NoDisplay::Refused {
                display: bytes.to_string_lossy().into_owned(),
                error: "it is set, and is not text offhand can read (not valid UTF-8)".to_owned(),
            }),
            Some(Ok(display)) => Self::connect_to(Some(display), wayland, limit),
            None => Self::connect_to(None, wayland, limit),
        }
    }

    /// Connects to `display`, as `DISPLAY` spells one. `wayland` says
    /// whether the session names a Wayland display.
    pub(crate) fn connect_to(
        display: Option<&str>,
        wayland: bool,
        limit: Duration,
    ) -> Result<Self, NoDisplay> {
        let Some(display) = display.filter(|display| !display.is_empty()) else {
            return Err(if wayland {
                NoDisplay::WaylandOnly
            } else {
                NoDisplay::NoSession
            });
        };
        match display_name::parse(display) {
            Ok(named) => Self::connect_at(&named.door(), named, display, limit),
            Err(Unnamed::Host) => Err(NoDisplay::NotLocal {
                display: display.to_owned(),
            }),
            Err(Unnamed::Unreadable) => Err(NoDisplay::Refused {
                display: display.to_owned(),
                error: "it is not written as a display of this computer is, such as :0".to_owned(),
            }),
        }
    }

    /// Connects to the X server that listens at the file `door`, for the
    /// display `named`, which `DISPLAY` spells `display`. All of it ends
    /// within `limit`, once the connection is there.
    pub(crate) fn connect_at(
        door: &Path,
        named: Named,
        display: &str,
        limit: Duration,
    ) -> Result<Self, NoDisplay> {
        Self::connect_with(door, named, display, limit, key(named.number))
    }

    /// `connect_at`, with the key the server asks for and the name of its
    /// kind.
    pub(crate) fn connect_with(
        door: &Path,
        named: Named,
        display: &str,
        limit: Duration,
        (kind, key): (Vec<u8>, Vec<u8>),
    ) -> Result<Self, NoDisplay> {
        let refused = |error: String| NoDisplay::Refused {
            display: display.to_owned(),
            error,
        };
        let stream = Local::open(door, limit).map_err(|error| refused(error.to_string()))?;
        let over = stream.over().clone();
        let _within = over.within(limit);
        let screen = named.screen;
        let conn = RustConnection::connect_to_stream_with_auth_info(stream, screen, kind, key)
            .map_err(|error| refused(error.to_string()))?;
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
            over,
            display: display.to_owned(),
            number: named.number,
            button_down: Duration::from_millis(Drive::default().button_down_millis.into()),
        })
    }

    /// Gives all waits for the server `all` together, for as long as what it
    /// returns lives.
    pub(crate) fn within(&self, all: Duration) -> Within {
        self.over.within(all)
    }

    pub(crate) const fn conn(&self) -> &RustConnection<Local> {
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
