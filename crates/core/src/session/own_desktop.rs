//! A session on the agent's own desktop, and one with no window yet.
//!
//! The agent's own desktop starts empty, so a session there cannot be
//! given a window when it is made: it is made `unbound`, opens its app, and
//! is given the window with `bind`. What background mode performs there is
//! in `background`: every accessibility action but `focus`, and `open`.
//! What it posts to a window there, and what `focus` does, is in
//! `own_input`.

use super::batch::Session;
use crate::actions::Command;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::{OpenTarget, Window, WindowHandle};

impl Session {
    /// Puts the session on `desktop`, as its mode allows: `invalid_args`
    /// for the agent's own desktop in drive mode, and in a dry run the
    /// session stays on the person's (see `Desktop::in_mode`). An auto
    /// session on the agent's own is a background session from here on.
    pub fn on_desktop(mut self, desktop: Desktop) -> Result<Self, Error> {
        self.desktop = desktop.in_mode(self.mode)?;
        if (self.mode, self.desktop) == (Mode::Auto, Desktop::Own) {
            self.mode = Mode::Background;
        }
        Ok(self)
    }

    /// The desktop the session works on.
    pub const fn desktop(&self) -> Desktop {
        self.desktop
    }

    /// Whether the session has a window.
    pub const fn bound(&self) -> bool {
        self.window.is_some()
    }

    /// Gives a session that has no window its window. `refused` for one
    /// that has: a session is one window from then on, until lines of its
    /// own open another and name what is in it (see `run_opening`).
    pub fn bind(&mut self, window: WindowHandle) -> Result<(), Error> {
        if self.bound() {
            return Err(Error::new(
                ErrorCode::Refused,
                "the session has its window already, and a session is one window",
            ));
        }
        self.window = Some(window);
        Ok(())
    }

    /// `bind`, by the window as a platform listed it, which the list of
    /// agents is told of.
    pub fn bind_to(&mut self, window: &Window) -> Result<(), Error> {
        self.bind(window.handle)?;
        if let Some(seat) = &self.stop_key.seat {
            seat.window(Some(window));
        }
        Ok(())
    }

    /// Takes the window back, and the snapshot of it: for a caller whose
    /// first read of the window failed, so that the session can be given
    /// another. What the session has counted and seen of the person stays.
    pub fn unbind(&mut self) {
        (self.window, self.snapshot, self.picture) = (None, None, None);
        (self.later, self.typing) = (None, None);
        (self.reshaped, self.unmoved) = (false, false);
        self.pieces = super::piece::Pieces::default();
    }
}

/// `unsupported` for an `open` that names neither an app nor a web
/// address, in a session on the agent's own desktop: a platform starts an
/// app there, or shows an `http` or `https` address in a browser it starts
/// there on a profile of offhand's own, and nothing else. `admit` asks this
/// before the safety gate, so the person is not asked about a line that
/// cannot run. An address that passes is judged by the gate like any other.
pub(super) fn opens(desktop: Desktop, command: &Command) -> Result<(), Error> {
    let (Desktop::Own, Command::Open { what }) = (desktop, command) else {
        return Ok(());
    };
    let target = OpenTarget::of(what)?;
    match &target {
        OpenTarget::App(_) => Ok(()),
        OpenTarget::Address(_) if target.shown_by_a_browser() => Ok(()),
        OpenTarget::Address(_) | OpenTarget::Folder(_) => Err(Error::new(
            ErrorCode::Unsupported,
            "on the agent's own desktop `open` starts an app by its name, or shows an `http` \
             or `https` address in a browser of its own. A folder, a file or any other address \
             is shown by an app of the person's, on their desktop, so nothing was opened and \
             nobody was asked",
        )),
    }
}

/// What a session with no window answers when it is asked to read one or
/// to act on one.
pub(super) fn no_window() -> Error {
    Error::new(
        ErrorCode::StaleRef,
        "the session has no window yet: `open` an app first, then choose its window",
    )
}
