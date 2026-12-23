//! Background mode: accessibility actions only, or `needs_drive`. On the
//! agent's own desktop it also opens apps (see `own_desktop`), and posts
//! clicks, the wheel, a drag, typed text and a plain key to a window (see
//! `own_input`), and moves, resizes, minimizes, maximizes and restores its
//! window (see `window`).

use std::time::Duration;

use super::admit::Step;
use super::own_drag;
use super::own_post::{self, HOLDS_A_KEY, Posting};
use super::point::Place;
use super::stop_key::StopKey;
use super::{state, window};
use crate::actions::{Button, Modifiers};
use crate::config::Limits;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::platform::{ElementAction, Platform, Posted, WindowHandle};

pub(super) fn perform(
    platform: &mut dyn Platform,
    step: &Step<'_>,
    limits: &Limits,
    (window, desktop): (Option<WindowHandle>, Desktop),
    stop_key: &mut StopKey,
    sleep: &mut dyn FnMut(Duration),
    posting: Posting<'_>,
) -> Result<(), Error> {
    let needs_drive = |why: &str| needs_drive(desktop, why);
    match step {
        Step::Act { handle, action } => match (desktop, action) {
            // Nothing is handed the keyboard there, and nothing is asked
            // of the platform: the session notes the element as the one
            // `type` and `key` go to (`own_input::target_after`).
            (Desktop::Own, ElementAction::Focus) => Ok(()),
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
        Step::Check { on, checked } => {
            let mut wait =
                |platform: &mut dyn Platform, time| stop_key.wait(platform, time, &mut *sleep);
            state::check(platform, on, *checked, limits, &mut wait)
        }
        // `choose::offered` stopped the line before this.
        Step::Choose { .. } => Err(needs_drive("only a click opens the list")),
        Step::Wait(time) => stop_key.wait(platform, *time, sleep),
        Step::Approved | Step::Already => Ok(()),
        Step::Window(change) => window::background(platform, (window, desktop), *change),
        Step::Scroll {
            on: Some(on @ Place::Point(_)),
            direction,
            amount,
        } => match desktop {
            // An accessibility action acts on an element, and a point names
            // none.
            Desktop::Person => Err(needs_drive("only the pointer reaches a point")),
            Desktop::Own => {
                own_post::mouse(platform, window, on, posting.rules, |x, y| Posted::Wheel {
                    x,
                    y,
                    direction: *direction,
                    amount: *amount,
                })
            }
        },
        Step::Click {
            on,
            button,
            double,
            modifiers,
        } => {
            let plain = plain_click(*button, *double, *modifiers);
            match (desktop, on) {
                (Desktop::Person | Desktop::Own, Place::Element(on))
                    if plain && on.element.capabilities.press =>
                {
                    platform.act(on.handle, &ElementAction::Press)
                }
                (Desktop::Own, _) if !modifiers.is_empty() => Err(needs_drive(HOLDS_A_KEY)),
                // There the click the element offers no action for is
                // posted to its window, and so is one on a point.
                (Desktop::Own, on) => {
                    own_post::mouse(platform, window, on, posting.rules, |x, y| Posted::Click {
                        x,
                        y,
                        button: *button,
                        double: *double,
                    })
                }
                (Desktop::Person, Place::Point(_)) => {
                    Err(needs_drive("only the pointer reaches a point"))
                }
                (Desktop::Person, Place::Element(_)) if !plain => {
                    Err(needs_drive("only a plain left click is a press"))
                }
                (Desktop::Person, Place::Element(_)) => {
                    Err(needs_drive("the element has no press action"))
                }
            }
        }
        Step::Scroll {
            on: Some(Place::Element(on)),
            direction,
            amount,
        } => {
            if !on.element.capabilities.scroll {
                return Err(needs_drive(match desktop {
                    Desktop::Person => "the element has no scroll action",
                    Desktop::Own => {
                        "the element has no scroll action, and `scroll X,Y down` turns the wheel \
                         at a pixel of a picture"
                    }
                }));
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
            // the app on that desktop, or refuses and starts nothing. An
            // app that ended there with no window fails too, and its error
            // says that it was started.
            Desktop::Own => platform.open(target, limits.open_names),
        },
        Step::Move { .. } => Err(needs_drive("`move` moves the pointer")),
        Step::Drag { from, to } => match desktop {
            Desktop::Person => Err(needs_drive("`drag` moves the pointer")),
            Desktop::Own => {
                let rules = posting.rules;
                own_drag::drag(platform, window, (from, to), rules, stop_key, sleep)
            }
        },
        // `on` is the typing target of the agent's own desktop.
        // It may be in a window the session's window owns.
        Step::Type { text, on: Some(to) } => {
            let window = posting.window(*to, window);
            own_post::text(platform, window, *to, text, stop_key, posting)
        }
        Step::Key {
            presses,
            on: Some(to),
        } => {
            let window = posting.window(*to, window);
            own_post::keys(platform, window, *to, presses, stop_key, posting.rules)
        }
        Step::Type { on: None, .. } => Err(keyboard(desktop, "`type`")),
        Step::Key { on: None, .. } => Err(keyboard(desktop, "`key`")),
    }
}

/// True for a single left click with no modifier: the one a press is.
pub(super) fn plain_click(button: Button, double: bool, modifiers: Modifiers) -> bool {
    match button {
        Button::Left => !double && modifiers.is_empty(),
        Button::Right | Button::Middle => false,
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
pub(super) fn needs_drive(desktop: Desktop, why: &str) -> Error {
    let place = match desktop {
        Desktop::Person => "",
        Desktop::Own => " on the agent's own desktop",
    };
    Error::new(
        ErrorCode::NeedsDrive,
        format!("background mode{place} cannot do this: {why}"),
    )
}
