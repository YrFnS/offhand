//! The server's session in the list of agents on this computer: what the
//! list is told of it, and what `status` says of that.

use offhand_core::agents::{Seat, State};
use offhand_core::error::Error;
use offhand_core::text::printable;

use super::Holder;
use super::stopped::Stopped;

/// Where the session stands in the list of agents.
#[derive(Default)]
pub enum Place {
    /// It acts on nothing, so it is no agent of the list.
    #[default]
    None,
    Seat(Seat),
    /// It should be in the list and cannot be, for this reason. It works
    /// all the same.
    Unlisted(Error),
}

impl Place {
    pub(super) const fn seat(&self) -> Option<&Seat> {
        match self {
            Self::Seat(seat) => Some(seat),
            Self::None | Self::Unlisted(_) => None,
        }
    }

    /// The line of `status`, with its line break, for a session that acts.
    pub(super) fn said(&self) -> String {
        let why = match self {
            Self::None => return String::new(),
            Self::Seat(seat) if seat.listed() => return format!("agent {}\n", seat.number()),
            Self::Seat(_) => "its entry cannot be written",
            Self::Unlisted(error) => &printable(&error.message),
        };
        format!(
            "in no list of agents: other agents cannot see this session, and `offhand stop` \
             cannot stop it ({why})\n"
        )
    }
}

impl Holder {
    /// Gives the session its place in the list, before it runs any line.
    #[must_use]
    pub fn placed(mut self, place: Place) -> Self {
        self.place = place;
        self
    }

    /// Tells the list the name the client gives itself.
    pub fn client(&self, name: &str) {
        if let Some(seat) = self.place.seat() {
            seat.client(name);
        }
    }

    /// Tells the list, after a call, the window and what the session does
    /// until the next one.
    pub fn tell(&self) {
        let Some(seat) = self.place.seat() else {
            return;
        };
        seat.window(self.bound.as_ref().map(|bound| &bound.window));
        seat.rests(match self.stopped() {
            Some(Stopped::Person | Stopped::Outside) => State::Stopped,
            Some(Stopped::Caller) => State::Paused,
            None if self.paused() => State::Paused,
            None => State::Ready,
        });
    }
}
