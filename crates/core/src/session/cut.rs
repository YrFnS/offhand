//! What the answer of a drive line that ended part way says of the part
//! that went out, whoever or whatever ended it: the person's stop or their
//! own input, the caller's stop, or a window that left the front.
//!
//! What was posted stays posted, so an answer without it would read as if
//! the line had done nothing, and a caller would send it again. Text and
//! keys are counted, in the words of the agent's own desktop (`after`). Any
//! other line is told as begun, in the words of an auto session (`Way`),
//! and how far it came.
//!
//! Of a secret field nothing is counted: how much of a password went out,
//! and of how much, tells how long it is.

use super::admit::{Holds, Step};
use super::own_post::after;
use super::result::Way;
use crate::error::Error;
use crate::perception::Element;
use crate::platform::{InputEvent, InputKey};
use crate::safety::secret_field;

/// What one line has posted so far. An event whose post failed is not in it.
#[derive(Debug, Default)]
pub(super) struct Sent {
    events: usize,
    characters: usize,
    presses: usize,
    buttons: usize,
    /// Whether some of the line's keys were for a secret field.
    secret: bool,
    /// Whether the steps that run are parts of a `set` line, which alone
    /// says what became of it.
    pub part: bool,
    /// Whether a drag that was cut short went back to its start to let go
    /// of the button (`drag::back`).
    pub back: bool,
}

impl Sent {
    /// How many of the line's events went out, from its first.
    pub const fn events(&self) -> usize {
        self.events
    }

    pub fn count(&mut self, event: &InputEvent) {
        self.events += 1;
        match event {
            InputEvent::Text(_) => self.characters += 1,
            InputEvent::KeyDown(InputKey::Key(_)) => self.presses += 1,
            InputEvent::ButtonDown(_) => self.buttons += 1,
            InputEvent::KeyDown(InputKey::Modifier(_))
            | InputEvent::KeyUp(_)
            | InputEvent::ButtonUp(_)
            | InputEvent::PointerMove { .. }
            | InputEvent::Wheel { .. } => {}
        }
    }

    /// The keys that follow go to `element`.
    pub fn goes_to(&mut self, element: Option<&Element>) {
        self.secret |= element.is_some_and(|element| secret_field(element).is_some());
    }

    /// `error`, which ended the line `step` part way, with how much of the
    /// line was posted before. The same error when nothing was.
    pub fn cut(&self, step: &Step<'_>, error: Error) -> Error {
        if self.events == 0 || self.part {
            return error;
        }
        let pressed = self.buttons > 0;
        let far = match step {
            _ if self.secret => ", and how much was posted is not told of a secret field",
            Step::Type { text, .. } | Step::SetByHand { value: text, .. }
                if self.characters > 0 =>
            {
                let all = text.replace("\r\n", "\n").chars().count();
                return after(self.characters, all, "characters", error);
            }
            Step::Key { presses, .. } if self.presses > 0 => {
                let all = presses.iter().map(|press| usize::from(press.repeat)).sum();
                return after(self.presses, all, "presses", error);
            }
            Step::Click { double: true, .. } if pressed => {
                return after(self.buttons, 2, "clicks", error);
            }
            Step::Click { .. } if pressed => " after its button was pressed and let go",
            Step::Drag { .. } if pressed && self.back => {
                " after its button was pressed: the pointer went back to where the drag began, \
                 and the button was let go there"
            }
            Step::Drag { .. } if pressed => {
                " after its button was pressed, which was let go where the pointer had come"
            }
            Step::SetByHand { .. } if self.buttons > 1 => {
                " after the click on the option, which may or may not be chosen"
            }
            Step::SetByHand { .. } if pressed => " after a click, and its list may still be open",
            Step::SetByHand { on, .. } if on.element.capabilities.typed => {
                " before any of its text, with the old text selected or gone"
            }
            Step::Click { .. } | Step::Drag { .. } | Step::SetByHand { .. } => {
                " before a button was pressed"
            }
            Step::Scroll { .. } => " before the wheel turned",
            Step::Move { .. } | Step::Hold(Holds::Mouse { .. }) => " on the pointer's way",
            Step::Type { .. } | Step::Key { .. } | Step::Hold(_) => {
                " before its first key was pressed"
            }
            // These post no input through here.
            Step::Release(_)
            | Step::Act { .. }
            | Step::Check { .. }
            | Step::Already
            | Step::Window(_)
            | Step::Open(_)
            | Step::Close(_)
            | Step::Upload(_)
            | Step::Clipboard(_)
            | Step::Wait(_)
            | Step::Approved => "",
        };
        let message = &error.message;
        let said = format!(
            "the line was {}{far}, and then: {message}",
            Way::Begun.said()
        );
        Error::new(error.code, said)
    }
}
