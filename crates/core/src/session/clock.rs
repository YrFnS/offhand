//! The session's clock, and how long the look for a change after its last
//! batch took. offhand's own loop reads both to time each step, and writes
//! nothing of what the look saw.

use std::time::{Duration, Instant};

use super::batch::Session;
use super::change::Screen;
use crate::error::{Error, ErrorCode};

/// A clock that counts from some moment of its own, and what it last
/// measured of the look after a batch.
pub(super) struct Clock {
    now: Box<dyn FnMut() -> Duration>,
    /// How long the look for a change after the last batch took. None when
    /// that batch did not look, and before the first batch.
    responded: Option<Duration>,
    /// When the session runs no further line (see `Session::ends_in`).
    until: Option<Duration>,
}

impl Default for Clock {
    /// The real clock, counting from the moment it was made.
    fn default() -> Self {
        let started = Instant::now();
        Self {
            now: Box::new(move || started.elapsed()),
            responded: None,
            until: None,
        }
    }
}

impl Clock {
    /// Forgets what the last batch's look took, as a new batch begins.
    pub(super) const fn forget(&mut self) {
        self.responded = None;
    }

    /// Runs `look`, the look for a change after a batch, and keeps how long
    /// it took.
    pub(super) fn response(&mut self, look: impl FnOnce() -> Screen) -> Screen {
        let started = (self.now)();
        let screen = look();
        self.responded = Some((self.now)().saturating_sub(started));
        screen
    }
}

impl Session {
    /// Replaces the clock the session and offhand's own loop time a step
    /// by, so a test reads the time its fake desktop has slept.
    #[must_use]
    pub fn with_clock(mut self, now: impl FnMut() -> Duration + 'static) -> Self {
        self.clock.now = Box::new(now);
        self
    }

    /// The time on the session's clock, from a moment of its own: only the
    /// time between two readings means anything.
    pub fn now(&mut self) -> Duration {
        (self.clock.now)()
    }

    /// Lets the session run lines for `time` from now. Each line after that
    /// is `refused`; the one that runs then is not cut short, and each kind
    /// of line has a limit of its own. A session still observes. By default
    /// it is held to no time.
    pub fn ends_in(&mut self, time: Duration) {
        self.clock.until = Some(self.now().saturating_add(time));
    }

    /// Whether the time `ends_in` gave it is over.
    pub fn out_of_time(&mut self) -> bool {
        let until = self.clock.until;
        until.is_some_and(|until| self.now() >= until)
    }

    /// `refused` once the session is out of time.
    pub(super) fn in_time(&mut self) -> Result<(), Error> {
        if self.out_of_time() {
            return Err(Error::new(
                ErrorCode::Refused,
                "the time this run was given is over, and no further line runs",
            ));
        }
        Ok(())
    }

    /// How long the last batch looked at its window for a change once its
    /// lines had run (see `run`). None when it did not look: a dry run, a
    /// batch that acted on nothing or failed as a whole, and before any.
    pub const fn responded(&self) -> Option<Duration> {
        self.clock.responded
    }
}
