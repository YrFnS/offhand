//! Whether a field took the text that `set` gave it.
//!
//! An app can answer that a value was set and keep what it had: an editor
//! that a web page draws, in a browser or in an app built on one, takes
//! what is typed and undoes every other change of its text. So a field that
//! says what it holds is read before the action and after it, and one that
//! still holds what it did fails the line. One that holds something else
//! than the text is left alone: a page may write a date or a number its own
//! way. So is one in a minimized window, whose page a browser tells anew only
//! once the window is back.

use std::time::Duration;

use super::admit::Step;
use super::stop_key::StopKey;
use crate::error::{Error, ErrorCode};
use crate::perception::Role;
use crate::platform::{
    ElementAction, ElementHandle, Platform, RawElement, WindowHandle, WindowState,
};

/// How often a field that shows no change is looked at, and the pause
/// between two looks. One that took the text costs a single look.
const LOOKS: usize = 20;
const PAUSE: Duration = Duration::from_millis(50);

/// A field that is about to be given a text it does not hold yet.
pub(super) struct Given {
    window: Option<WindowHandle>,
    handle: ElementHandle,
    held: String,
}

/// What the field of a text field holds, unless it does not say or is a
/// secret or longer than what is read of it.
fn holds(field: RawElement) -> Option<String> {
    // Of a text that is read in part the end may be what changed.
    let whole = !field.state.password && !field.state.text_unread;
    let told = field.role == Role::TextField && whole;
    field.value.filter(|_| told)
}

impl Given {
    /// Reads the field `step` sets. None for every other step, for a field
    /// that says nothing of what it holds, and for one that holds the text.
    pub fn before(
        platform: &mut dyn Platform,
        window: Option<WindowHandle>,
        step: &Step<'_>,
    ) -> Result<Option<Self>, Error> {
        let Step::Act {
            handle,
            action: ElementAction::SetValue(text),
        } = step
        else {
            return Ok(None);
        };
        let held = holds(platform.element(*handle)?).filter(|held| held != text);
        Ok(held.map(|held| Self {
            window,
            handle: *handle,
            held,
        }))
    }

    /// `unsupported` when the field goes on holding what it did.
    pub fn took(
        &self,
        platform: &mut dyn Platform,
        stop_key: &mut StopKey,
        sleep: &mut dyn FnMut(Duration),
    ) -> Result<(), Error> {
        for look in 0..LOOKS {
            if look > 0 {
                stop_key.wait(platform, PAUSE, sleep)?;
            }
            // A field that is gone, as one that its page draws anew, tells
            // nothing against the text.
            let now = platform.element(self.handle).ok().and_then(holds);
            if now.as_ref() != Some(&self.held) {
                return Ok(());
            }
            let placed = self.window.map(|window| platform.window(window, None));
            if placed.is_some_and(|is| is.is_ok_and(|is| is.state == WindowState::Minimized)) {
                return Ok(());
            }
        }
        Err(Error::new(
            ErrorCode::Unsupported,
            "the app said that the text was set, and the field still holds what it did: it may \
             take text from the keyboard only. Unless what it holds is right, give it the keyboard with `focus`, then `type` \
             the text; behind the person's windows only the agent's own desktop does that",
        ))
    }
}
