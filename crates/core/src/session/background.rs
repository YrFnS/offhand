//! Background mode: accessibility actions only, or `needs_drive`.

use std::time::Duration;

use super::admit::Step;
use super::point::Place;
use super::state;
use crate::actions::Button;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::platform::{ElementAction, Platform};

pub(super) fn perform(
    platform: &mut dyn Platform,
    step: &Step<'_>,
    limits: &Limits,
    pause: &mut dyn FnMut(&mut dyn Platform, Duration) -> Result<(), Error>,
) -> Result<(), Error> {
    match step {
        Step::Act { handle, action } => platform.act(*handle, action),
        Step::Check { on, checked } => state::check(platform, on, *checked, limits, pause),
        Step::Wait(time) => pause(platform, *time),
        Step::Approved | Step::Already => Ok(()),
        // An accessibility action acts on an element, and a point names none.
        Step::Click {
            on: Place::Point(_),
            ..
        }
        | Step::Scroll {
            on: Some(Place::Point(_)),
            ..
        } => Err(needs_drive("only the pointer reaches a point")),
        Step::Click {
            on: Place::Element(on),
            button,
            double,
            modifiers,
        } => {
            let plain = match button {
                Button::Left => !double && modifiers.is_empty(),
                Button::Right | Button::Middle => false,
            };
            if !plain {
                return Err(needs_drive("only a plain left click is a press"));
            }
            if !on.element.capabilities.press {
                return Err(needs_drive("the element has no press action"));
            }
            platform.act(on.handle, &ElementAction::Press)
        }
        Step::Scroll {
            on: Some(Place::Element(on)),
            direction,
            amount,
        } => {
            if !on.element.capabilities.scroll {
                return Err(needs_drive("the element has no scroll action"));
            }
            let action = ElementAction::Scroll {
                direction: *direction,
                amount: *amount,
            };
            platform.act(on.handle, &action)
        }
        Step::Scroll { on: None, .. } => Err(needs_drive("a scroll with no element")),
        Step::Open(_) => Err(needs_drive(
            "what `open` opens comes to the front and takes the keyboard",
        )),
        Step::Move { .. } => Err(needs_drive("`move` moves the pointer")),
        Step::Drag { .. } => Err(needs_drive("`drag` moves the pointer")),
        Step::Type { .. } => Err(keyboard("`type`")),
        Step::Key { .. } => Err(keyboard("`key`")),
    }
}

/// What background mode answers a `type` or `key` line, wherever keyboard
/// focus is: it posts no keys.
pub(super) fn keyboard(verb: &str) -> Error {
    needs_drive(&format!("{verb} uses the keyboard"))
}

fn needs_drive(why: &str) -> Error {
    Error::new(
        ErrorCode::NeedsDrive,
        format!("background mode cannot do this: {why}"),
    )
}
