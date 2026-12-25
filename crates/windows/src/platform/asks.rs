//! A question to the person, from the desktop the platform works on, and what
//! is drawn over theirs.

use std::time::Duration;

use offhand_core::error::Error;
use offhand_core::platform::{Answer, Drawing};

use super::WindowsPlatform;
use crate::drawn::Drawn;

impl WindowsPlatform {
    /// Sets how long typing waits after each character, which is the
    /// setting `drive.type_pause_millis`. A new platform has its default.
    pub const fn set_typing_pause(&mut self, pause: Duration) {
        self.typing_pause = pause;
    }

    /// What `Platform::draw` does. The window is made with the first drawing
    /// and goes with an empty one.
    pub(super) fn draws(&mut self, drawing: &Drawing) -> Result<(), Error> {
        if drawing.is_empty() {
            self.drawn = None;
            return Ok(());
        }
        let drawn = match self.drawn.take() {
            Some(drawn) => drawn,
            None => Drawn::new()?,
        };
        drawn.draw(drawing)?;
        self.drawn = Some(drawn);
        Ok(())
    }

    pub(super) fn asks(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        let answer = match &self.own {
            Some(_) => crate::own_desktop::ask(question, wait),
            None => crate::dialog::ask(question, wait),
        };
        // What the person did to answer is not theirs taking over.
        if let Some(person) = &mut self.person {
            person.forget();
        }
        answer
    }
}
