//! A question to the person, from the desktop the platform works on.

use std::time::Duration;

use offhand_core::error::Error;
use offhand_core::platform::Answer;

use super::WindowsPlatform;

impl WindowsPlatform {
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
