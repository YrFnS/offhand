//! The watch on the person's own input, as a batch starts and ends it, and
//! the keys that are given back with it; and what is drawn for them and asked
//! of them.

use std::time::Duration;

use offhand_core::config::Apps;
use offhand_core::error::Error;
use offhand_core::platform::{Answer, Drawing, PersonInput, PersonWatch};

use super::LinuxPlatform;
use crate::drawn::Drawn;
use crate::person::Person;

impl LinuxPlatform {
    /// Sets the wait after each character a `Text` types, the setting
    /// `drive.type_pause_millis`. A new platform has its default.
    pub const fn set_typing_pause(&mut self, pause: Duration) {
        self.typing_pause = pause;
    }

    /// Sets which apps `open` does not start, and whose notifications are not
    /// shown to the agent. A new platform starts and shows any.
    pub fn set_apps(&mut self, apps: &Apps) {
        self.apps.clone_from(apps);
        if let Some(own) = &mut self.own {
            own.keeps_out(apps);
        }
    }

    /// Sets how long a key lent to a typed character stays lent after its last
    /// press: `drive.type_settle_millis`. A new platform has its default.
    pub fn set_typing_settle(&mut self, settle: Duration) {
        self.lends.settle(settle);
    }

    /// What `Platform::draw` does. A connection of its own holds what is drawn,
    /// made with the first drawing.
    pub(super) fn draws(&mut self, drawing: &Drawing) -> Result<(), Error> {
        if drawing.is_empty() {
            self.drawn = None;
            return Ok(());
        }
        let mut drawn = match self.drawn.take() {
            Some(drawn) => drawn,
            None => Drawn::new(self.request)?,
        };
        drawn.draw(drawing)?;
        self.drawn = Some(drawn);
        Ok(())
    }

    /// What `Platform::confirm` does: a window of our own that only a person's
    /// mouse answers (`dialog`). Nothing is drawn while it shows: a drawing
    /// holds what an agent wrote and the question is offhand's own, so the
    /// drawing is taken away before the question opens and put back when it
    /// is answered, without what had its time meanwhile. What another
    /// platform drew, of this offhand or of another, the question unmaps
    /// before it shows, and that drawing looks for the question itself from
    /// then on (`drawn_rules`).
    pub(super) fn asks(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        let shown = self.drawn.take().and_then(Drawn::last);
        let answer = crate::dialog::ask(question, wait, self.request);
        if let Some((drawing, since)) = shown {
            // One that cannot be put back is said by the next drawing that
            // fails.
            _ = self.draws(&drawing.left(since.elapsed()));
        }
        self.person.iter().for_each(Person::forget);
        answer
    }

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
