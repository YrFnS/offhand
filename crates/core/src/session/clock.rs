//! The session's clock, and how long the look for a change after its last
//! batch took. offhand's own loop reads both to time each step, and writes
//! nothing of what the look saw.

use std::time::{Duration, Instant};

use super::batch::Session;
use super::change::Screen;

/// A clock that counts from some moment of its own, and what it last
/// measured of the look after a batch.
pub(super) struct Clock {
    now: Box<dyn FnMut() -> Duration>,
    /// How long the look for a change after the last batch took. None when
    /// that batch did not look, and before the first batch.
    responded: Option<Duration>,
}

impl Default for Clock {
    /// The real clock, counting from the moment it was made.
    fn default() -> Self {
        let started = Instant::now();
        Self {
            now: Box::new(move || started.elapsed()),
            responded: None,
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

    /// How long the last batch looked at its window for a change once its
    /// lines had run (see `run`). None when it did not look: a dry run, a
    /// batch that acted on nothing or failed as a whole, and before any.
    pub const fn responded(&self) -> Option<Duration> {
        self.clock.responded
    }
}
