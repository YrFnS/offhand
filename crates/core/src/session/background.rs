//! Background mode: accessibility actions only, or `needs_drive`. On the
//! agent's own desktop it also opens apps, and gives no element the
//! keyboard (see `own_desktop`).

use std::time::Duration;

use super::admit::Step;
use super::point::Place;
use super::state;
use crate::actions::Button;
use crate::config::Limits;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::platform::{ElementAction, Platform};

pub(super) fn perform(
    platform: &mut dyn Platform,
    step: &Step<'_>,
    limits: &Limits,
    desktop: Desktop,
    pause: &mut dyn FnMut(&mut dyn Platform, Duration) -> Result<(), Error>,
) -> Result<(), Error> {
    let needs_drive = |why: &str| needs_drive(desktop, why);
    match step {
        Step::Act { handle, action } => match (desktop, action) {
            (Desktop::Own, ElementAction::Focus) => Err(needs_drive(
                "`focus` hands an element the keyboard, and the keyboard is the person's",
            )),
            (Desktop::Person, ElementAction::Focus)
            | (
                Desktop::Person | Desktop::Own,
                ElementAction::Press
                | ElementAction::SetValue(_)
                | ElementAction::Scroll { .. }
                | ElementAction::Toggle
                | ElementAction::Expand
                | ElementAction::Collapse
                | ElementAction::Select,
            ) => platform.act(*handle, action),
        },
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
        Step::Open(target) => match desktop {
            Desktop::Person => Err(needs_drive(
                "what `open` opens comes to the front and takes the keyboard",
            )),
            // There it takes nothing from the person: the platform starts
            // the app on that desktop, or refuses and starts nothing.
            Desktop::Own => platform.open(target, limits.open_names),
        },
        Step::Move { .. } => Err(needs_drive("`move` moves the pointer")),
        Step::Drag { .. } => Err(needs_drive("`drag` moves the pointer")),
        Step::Type { .. } => Err(keyboard(desktop, "`type`")),
        Step::Key { .. } => Err(keyboard(desktop, "`key`")),
    }
}

/// What background mode answers a `type` or `key` line, wherever keyboard
/// focus is: it posts no keys.
pub(super) fn keyboard(desktop: Desktop, verb: &str) -> Error {
    needs_drive(desktop, &format!("{verb} uses the keyboard"))
}

/// The refusal names the agent's own desktop for a session that works
/// there, where drive mode would not do the line either: it acts on the
/// person's desktop.
fn needs_drive(desktop: Desktop, why: &str) -> Error {
    let place = match desktop {
        Desktop::Person => "",
        Desktop::Own => " on the agent's own desktop",
    };
    Error::new(
        ErrorCode::NeedsDrive,
        format!("background mode{place} cannot do this: {why}"),
    )
}
