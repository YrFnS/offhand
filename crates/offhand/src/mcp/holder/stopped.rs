//! Who stopped the server's session, and who may lift that.

use offhand_core::agents::Seat;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::session::HALTED;
use offhand_core::text::printable;

use super::Holder;

/// Why a session is stopped. `resume` lifts the first kind and no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stopped {
    /// The caller asked, with the tool `stop`.
    Caller,
    /// The person at the machine pressed the stop key. Core's session saw
    /// it, this one or the one beside it, and nothing lifts it.
    Person,
    /// The person asked for it from outside, with `offhand stop`. The place
    /// in the list holds that stop, and nothing lifts it there either.
    Outside,
}

impl Holder {
    /// Why the session is stopped, if it is. A stop from outside is looked
    /// for here, so one that was asked for between two calls refuses the
    /// next one. It outranks the caller's own, which `resume` lifts.
    pub(super) fn stopped(&self) -> Option<Stopped> {
        if self.seat.as_ref().is_some_and(Seat::stop_asked) {
            return Some(Stopped::Outside);
        }
        if self.side.stopped_by_key() {
            return Some(Stopped::Person);
        }
        self.side.halted().then_some(Stopped::Caller)
    }

    /// What `status` says of whether the session goes on. `unwatched` is
    /// why its stop key cannot be watched, when it cannot.
    pub(super) fn state(&self, unwatched: Option<&Error>) -> String {
        let stopped = self.stopped();
        let state = match stopped {
            None if self.used_up() => {
                "used up: the session has taken up every line limits.session_lines allows, so act \
                 is refused until the server restarts"
            }
            None if self.paused() => match self.mode {
                Mode::Auto => {
                    "paused by the person's own mouse or keyboard, by input another program \
                     posted, or because neither can be watched: no real input, no focus and no \
                     line on the window while it is in front, and any other line still runs; \
                     unpause lifts it when the person says so"
                }
                // Only drive mode is ever paused.
                Mode::DryRun | Mode::Guide | Mode::Background | Mode::Drive => {
                    "paused by the person's own mouse or keyboard, by input another program \
                     posted, or because neither can be watched; unpause lifts it when the person \
                     says so"
                }
            },
            None => "running",
            Some(Stopped::Caller) => "stopped by the caller; resume lifts it",
            Some(Stopped::Person) => {
                "stopped by the person at the machine; only restarting the server continues"
            }
            Some(Stopped::Outside) => {
                "stopped by the person from outside, with `offhand stop`; only restarting the \
                 server continues"
            }
        };
        // The person's stop is the whole story; short of it, a look that
        // failed is why no line will run. Its message can hold OS text.
        let unwatched = match (stopped, unwatched) {
            (Some(Stopped::Person | Stopped::Outside), Some(_) | None)
            | (Some(Stopped::Caller) | None, None) => String::new(),
            (Some(Stopped::Caller) | None, Some(error)) => {
                format!("; {}", printable(&error.message))
            }
        };
        format!("{state}{unwatched}")
    }

    /// Makes `observe` and `act` fail with `refused` until `resume`. The
    /// person's stop stays the person's: the caller's own could be lifted.
    pub fn stop(&mut self) {
        self.side.halt();
    }

    /// Lifts the caller's own stop, and no other kind.
    pub fn resume(&mut self) {
        self.side.lift();
    }

    /// An error while the session is stopped, saying by whom.
    pub fn running(&self) -> Result<(), Error> {
        match self.stopped() {
            None => Ok(()),
            Some(Stopped::Caller) => Err(Error::new(ErrorCode::Refused, HALTED)),
            Some(Stopped::Person) => Err(Error::new(
                ErrorCode::Refused,
                "the person at the machine stopped the session with the stop key; no tool lifts \
                 that stop, and only restarting the server continues",
            )),
            Some(Stopped::Outside) => Err(Error::new(
                ErrorCode::Refused,
                "the person stopped this session from outside, with `offhand stop`; no tool \
                 lifts that stop, and only restarting the server continues",
            )),
        }
    }
}
