//! What `status` says of the person's mouse and keyboard in auto mode.

use offhand_core::desktop::Desktop;
use offhand_core::modes::Mode;
use offhand_core::session::{RealInput, Session};

use super::Holder;

impl Holder {
    /// Whether the session may use them, with a line break: what the
    /// setting `drive.allow` says until a session has asked the person, and
    /// then what they said. Empty in the other modes, whose name says it,
    /// and on the agent's own desktop, which no real input reaches.
    pub(super) fn real_input(&self) -> String {
        match (self.mode, self.own.desktop) {
            (Mode::DryRun | Mode::Background | Mode::Drive, _) | (Mode::Auto, Desktop::Own) => {
                String::new()
            }
            (Mode::Auto, Desktop::Person) => {
                let session = self.bound.as_ref().map(|bound| &bound.session);
                let session = session.or(self.own.opening.as_ref());
                let unasked = RealInput::from(self.drive.allow);
                let now = session.and_then(Session::real_input).unwrap_or(&unasked);
                format!("real input {}\n", now.said())
            }
        }
    }
}
