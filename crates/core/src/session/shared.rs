//! A session as one agent of several on the computer (see `agents`): what
//! it tells the list, and the claim on its window.

use std::cell::RefCell;

use super::batch::Session;
use super::change;
use super::side::Side;
use crate::actions::Command;
use crate::agents::{Seat, State};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::{Platform, WindowHandle};

/// Whether `command` acts on the session's window. `open` starts or shows
/// something else, and `close` looks itself who works what it closes.
fn on_the_window(command: &Command) -> bool {
    change::acts(command) && !matches!(command, Command::Open { .. } | Command::Close { .. })
}

/// The windows that go with `of`: those it owns, and those that own it. One
/// that is not listed owns nothing that can be told, and can have owners.
fn kin(platform: &mut dyn Platform, of: WindowHandle) -> Result<Vec<WindowHandle>, Error> {
    let mut kin = match platform.owned(of) {
        Err(gone) if gone.code == ErrorCode::StaleRef => Vec::new(),
        owned => owned?,
    };
    kin.extend(platform.owners(of)?);
    Ok(kin)
}

impl Session {
    /// Gives the session its place in the list of agents: from here on its
    /// window is its own while it works it, and `offhand stop` stops it. A
    /// seat that is not in the list keeps every line that acts from running
    /// (see `begins`). None is for a session that nobody has to know of: a
    /// dry run.
    #[must_use]
    pub fn with_seat(mut self, seat: Option<Seat>) -> Self {
        self.stop_key.seat = seat;
        self
    }

    /// Makes the session one of the two of a server (see `side`). By
    /// default it is alone.
    #[must_use]
    pub fn with_side(mut self, side: Side) -> Self {
        self.stop_key.side = side;
        self
    }

    /// Whether the last batch ran no line because another agent works the
    /// window, or because that could not be told.
    pub const fn kept_off(&self) -> bool {
        self.kept_off
    }

    /// Lifts a pause, and nothing else: `refused` when the session is not
    /// paused, when the person has stopped it, which nothing lifts, and
    /// when they used their mouse or keyboard while this listened, for
    /// `drive.pause_quiet_millis`. It posts nothing and reads no screen.
    pub fn resume(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        let (stop_key, sleep) = (&mut self.stop_key, &mut *self.pause);
        let lifted = self.person.resume(platform, stop_key, sleep);
        self.rests();
        lifted
    }

    /// A look at the stop key, in the modes that act: `refused` once the
    /// person has stopped the session, and while the key cannot be watched.
    /// It reads no screen. `run` looks by itself; this is for a caller that
    /// wants to know between two calls. Nothing is held down between two
    /// lines (see `held`), so a stop seen here leaves nothing held.
    pub fn may_act(&mut self, platform: &mut dyn Platform) -> Result<(), Error> {
        match self.mode {
            Mode::DryRun => Ok(()),
            Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
                let may = self.stop_key.check(platform);
                if self.stopped() {
                    // Nothing of a stopped session stays over their screen.
                    _ = self.wipes(platform);
                    self.rests();
                }
                may
            }
        }
    }

    /// What comes before the first line of `batch`: the list is told that a
    /// batch runs, and a batch with a line that acts on the window claims
    /// it. The order counts (see `agents::claim`): the look for a stop
    /// before the first line comes after the list was told. When it cannot
    /// be told, a batch with a line that acts is `refused`.
    pub(super) fn begins(
        &mut self,
        platform: &mut dyn Platform,
        batch: &[Command],
    ) -> Result<(), Error> {
        self.kept_off = false;
        let seat = match self.mode {
            Mode::DryRun => return Ok(()),
            Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
                self.stop_key.seat.as_ref()
            }
        };
        let Some(seat) = seat else { return Ok(()) };
        let told = seat.working();
        if batch.iter().any(change::acts) {
            told?;
        }
        match self.window {
            // The look before the first line refuses a stopped session.
            Some(window) if batch.iter().any(on_the_window) && !seat.stop_asked() => {
                let display = platform.display_number();
                let platform = RefCell::new(platform);
                let kin = &mut |of| kin(&mut **platform.borrow_mut(), of);
                let made_by = &mut |of| platform.borrow_mut().made_by(of);
                let claimed = seat.claim(display, window, kin, made_by);
                self.kept_off = claimed.is_err();
                claimed
            }
            Some(_) | None => Ok(()),
        }
    }

    /// Tells the list what the session does while no line of it runs.
    pub(super) fn rests(&self) {
        let Some(seat) = &self.stop_key.seat else {
            return;
        };
        seat.rests(if self.stopped() {
            State::Stopped
        } else if self.paused() {
            State::Paused
        } else {
            State::Ready
        });
    }
}
