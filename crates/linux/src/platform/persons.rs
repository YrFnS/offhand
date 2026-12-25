//! The watch on the person's own input, as a batch starts and ends it, and
//! the keys that are given back with it.

use offhand_core::error::Error;
use offhand_core::platform::{PersonInput, PersonWatch};

use super::LinuxPlatform;
use crate::person::Person;

impl LinuxPlatform {
    /// What `Platform::person_input` answers.
    pub(super) fn watch_person(
        &mut self,
        watch: PersonWatch,
    ) -> Result<Option<PersonInput>, Error> {
        match watch {
            PersonWatch::Start { moves } => {
                // A batch begins: nothing stays lent or held from before
                // it, by this offhand or by one that was killed.
                self.lends.recover(&self.desktop, true)?;
                self.lends.give_back(&self.desktop, true)?;
                // The old watch ends first: two would each hold a thread.
                self.person = None;
                self.persons_server()?;
                let started = Person::start(moves, self.request)?;
                let seen = started.seen()?;
                self.person = Some(started);
                Ok(Some(seen))
            }
            PersonWatch::Look => self.person.as_ref().map(Person::seen).transpose(),
            PersonWatch::End => {
                self.person = None;
                // The batch is over: its lent keys are given back, once
                // their settle time has passed.
                self.lends.give_back(&self.desktop, true)?;
                Ok(None)
            }
        }
    }
}
