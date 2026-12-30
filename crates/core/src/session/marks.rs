//! What the person sees of a session on their own desktop: a frame around the
//! element a line is about to act on, and a bar that says what the session
//! does (the settings `[marks]`, both off by default).
//!
//! Nothing here decides anything. The frame is drawn and stands for
//! `marks.before_millis` before the line is checked at all, so every check
//! reads the screen as it is after that wait, and the stop key and the
//! person's own input end the wait as they end any. The frame is drawn only
//! where the window of the element shows, since a frame over another window
//! would point at what is not meant.
//!
//! The bar takes no click, and so has no button: a button of offhand's own in
//! front of the person would be one that the agent's own clicks could reach.
//! It names the key that stops the session, and the questions of offhand keep
//! their own window.
//!
//! A drawing that fails is said once with the result of the batch, and stops
//! nothing.

use std::time::Duration;

use super::batch::Session;
use super::names::numbers;
use crate::actions::Command;
use crate::config::Marks;
use crate::desktop::Desktop;
use crate::error::Error;
use crate::modes::Mode;
use crate::platform::{At, Colour, Drawing, Form, Label, Platform, frame};
use crate::text::quote;

/// The most characters of a name the bar shows.
const CHARS: usize = 40;

/// What is drawn for a session, and how it is set.
#[derive(Debug, Default)]
pub(super) struct Drawn {
    pub(super) marks: Marks,
    /// What `[marks]` asks for now. The platform is given it with what the
    /// agent drew (`Session::shows`).
    pub(super) now: Drawing,
    /// When the agent last drew in a mode that acts: what it drew goes
    /// `marks.stay_seconds` after that.
    pub(super) since: Option<std::time::Instant>,
    /// Why it was not drawn, until that is told.
    failed: Option<String>,
    /// Whether it was told once.
    told: bool,
}

impl Session {
    /// Takes from `marks` what the person is shown of the session on their
    /// desktop, in place of nothing.
    #[must_use]
    pub fn with_marks(mut self, marks: &Marks) -> Self {
        self.drawn.marks = marks.clone();
        self
    }

    const fn draws(&self) -> bool {
        let marks = &self.drawn.marks;
        let theirs = matches!(self.desktop, Desktop::Person);
        let acts = match self.mode {
            Mode::DryRun | Mode::Guide => false,
            Mode::Background | Mode::Auto | Mode::Drive => true,
        };
        theirs && acts && (marks.next_action || marks.state)
    }

    /// Shows what `command`, the line `number`, is about to do, and gives the
    /// person `marks.before_millis` to see the frame.
    pub(super) fn marks_line(
        &mut self,
        platform: &mut dyn Platform,
        number: usize,
        command: &Command,
    ) -> Result<(), Error> {
        if !self.draws() || !super::change::acts(command) {
            return Ok(());
        }
        let element = numbers(command).first().copied();
        let element = element.and_then(|id| self.live()?.element(id));
        // Its first word alone: the rest can be a text that is typed.
        let said = command.to_string();
        let word = said.split(' ').next().unwrap_or_default();
        let mut says = format!("line {number}: {word}");
        if let Some(element) = element.filter(|element| !element.name.is_empty()) {
            says = format!("{says} {}", quote(&element.name, CHARS));
        }
        let bounds = element.and_then(|element| element.bounds);
        let forms = bounds.filter(|_| self.drawn.marks.next_action);
        let shown = match (forms, self.window) {
            (Some(at), Some(window)) => {
                let x = at.x.saturating_add_unsigned(at.width / 2);
                let y = at.y.saturating_add_unsigned(at.height / 2);
                platform.shows_at(window, x, y).unwrap_or(false)
            }
            _ => false,
        };
        let forms = forms.filter(|_| shown).map(|at| Form {
            colour: Colour::Orange,
            parts: frame(at),
        });
        let stands = forms.is_some();
        self.draw(platform, forms.into_iter().collect(), Colour::Blue, &says);
        let before = Duration::from_millis(self.drawn.marks.before_millis.into());
        if !stands || before.is_zero() {
            return Ok(());
        }
        let (stop_key, sleep) = (&mut self.stop_key, &mut *self.pause);
        match self.mode {
            Mode::Drive => self.person.wait(platform, stop_key, before, sleep),
            Mode::DryRun | Mode::Guide | Mode::Background | Mode::Auto => {
                stop_key.wait(platform, before, sleep)
            }
        }
    }

    /// Takes the frame away once a batch is over, and says what the session
    /// does until the next. It adds to `notes` why something was not drawn.
    pub(super) fn marks_end(&mut self, platform: &mut dyn Platform, notes: &mut Vec<String>) {
        if self.stopped() {
            // Nothing an agent drew stays over the screen of a stopped session.
            _ = self.wipes(platform);
        }
        if self.draws() {
            let (colour, says) = if self.stopped() {
                (Colour::Red, "stopped")
            } else if self.paused() {
                (Colour::Red, "paused by your mouse or keyboard")
            } else {
                (Colour::Green, "waits for the agent")
            };
            self.draw(platform, Vec::new(), colour, says);
        }
        if let Some(failed) = self.drawn.failed.take().filter(|_| !self.drawn.told) {
            self.drawn.told = true;
            notes.push(failed);
        }
    }

    fn draw(&mut self, platform: &mut dyn Platform, forms: Vec<Form>, colour: Colour, says: &str) {
        let marks = &self.drawn.marks;
        let mut text = format!("offhand  {says}");
        if let Some(stops) = self.stop_key.said().filter(|_| !self.stopped()) {
            text = format!("{text}  ({stops} stops it)");
        }
        let bar = marks.state.then_some(Label {
            text,
            colour,
            at: At::Corner(marks.corner),
        });
        let drawing = Drawing {
            forms,
            labels: bar.into_iter().collect(),
            brief: None,
        };
        if drawing == self.drawn.now {
            return;
        }
        self.drawn.now = drawing;
        if let Err(error) = self.shows(platform) {
            let why = format!("what `[marks]` in the config asks for is not drawn: {error}");
            self.drawn.failed.get_or_insert(why);
        }
    }
}
