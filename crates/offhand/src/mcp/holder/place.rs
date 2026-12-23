//! The server's session in the list of agents on this computer: what the
//! list is told of it, and what `status` says of that.

use offhand_core::agents::{Seat, State};
use offhand_core::text::printable;

use super::Holder;
use super::stopped::Stopped;

impl Holder {
    /// Gives the session its seat, before it runs any line.
    #[must_use]
    pub fn placed(mut self, seat: Option<Seat>) -> Self {
        self.seat = seat;
        self
    }

    /// Gives up its seat: it was found that the server can act on nothing.
    pub fn leaves_the_list(&mut self) {
        self.seat = None;
    }

    /// What `status` says of the place in the list, with a line break. A
    /// session that acts on nothing has none, and says nothing.
    pub(super) fn place(&self) -> String {
        let listed = self.seat.as_ref().map(Seat::listed);
        listed.map_or_else(String::new, |listed| match listed {
            Ok(number) => format!("agent {number}\n"),
            Err(error) => format!(
                "not in the list of agents, so act runs no line that acts; the next such act \
                 tries again ({})\n",
                printable(&error.message)
            ),
        })
    }

    /// Tells the list the name the client gives itself.
    pub fn client(&self, name: &str) {
        if let Some(seat) = &self.seat {
            seat.client(name);
        }
    }

    /// Tells the list, after a call, the window and what the session does
    /// until the next one.
    pub fn tell(&self) {
        let Some(seat) = &self.seat else {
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
