//! Background mode: accessibility actions only, or `needs_drive`. On the
//! agent's own desktop it also opens apps (see `own_desktop`), and posts
//! clicks, the wheel, a drag, typed text and a plain key to a window (see
//! `own_input`), and moves, resizes, minimizes, maximizes and restores its
//! window (see `window`).

use std::time::Duration;

use super::admit::Step;
use super::drive::no_place;
use super::fresh::Spot;
use super::own_drag;
use super::own_mouse;
use super::own_post::{self, Posting};
use super::point::{Frame, Place};
use super::stop_key::StopKey;
use super::{close, state, upload, window};
use crate::actions::{Button, Clip, Command, Modifiers, Target, WindowChange};
use crate::config::Limits;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Element;
use crate::platform::{ElementAction, Platform, Posted, WindowHandle};

/// Why nothing is held here.
pub(super) const HOLDS: &str = "`hold` keeps down a key or a button of the real keyboard and mouse";
const CLOSES: &str = "`close` takes windows off the person's desktop";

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
        Step::SetByHand { .. } => Err(needs_drive("only a click or the keyboard sets it")),
        Step::Wait(time) => stop_key.wait(platform, *time, sleep),
        // `line` runs a `clipboard` line itself.
        Step::Approved | Step::Already | Step::Clipboard(_) => Ok(()),
        Step::Window(change) => window::background(platform, (window, desktop), *change),
        Step::Scroll {
            on: Some(on @ Place::Point(..)),
            direction,
            amount,
        } => match desktop {
            // An accessibility action acts on an element, and a point names
            // none.
            Desktop::Person => Err(needs_drive("only the pointer reaches a point")),
            Desktop::Own => own_mouse::wheel(platform, window, on, |x, y| Posted::Wheel {
                x,
                y,
                direction: *direction,
                amount: *amount,
            }),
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
                // There the click the element offers no action for is
                // posted to its window, and so is one on a point.
                (Desktop::Own, on) => {
                    let click = (*button, *double, *modifiers);
                    own_mouse::click(platform, window, on, click, posting.rules, stop_key, sleep)
                }
                (Desktop::Person, Place::Point(..)) => {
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
        Step::Scroll { on: None, .. } => Err(no_place()),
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
        Step::Close(closing) => match desktop {
            Desktop::Person => Err(needs_drive(CLOSES)),
            Desktop::Own => close::perform(platform, closing, limits, &mut |platform, time| {
                stop_key.wait(platform, time, &mut *sleep)
            }),
        },
        // The platform names the file in the dialog, with nothing taken from
        // the person, or says that it cannot.
        Step::Upload(uploading) => {
            upload::perform(platform, uploading, limits, &mut |platform, time| {
                stop_key.wait(platform, time, &mut *sleep)
            })
        }
        Step::Move { .. } => Err(needs_drive("`move` moves the pointer")),
        Step::Hold(_) | Step::Release(_) => Err(needs_drive(HOLDS)),
        Step::Drag { from, to } => match desktop {
            Desktop::Person => Err(needs_drive("`drag` moves the pointer")),
            Desktop::Own => {
                let how = (posting.rules, posting.speed);
                own_drag::drag(platform, window, (from, to), how, stop_key, sleep)
            }
        },
        // `on` is the typing target of the agent's own desktop.
        // It may be in a window the session's window owns.
        Step::Type {
            text, on: Some(to), ..
        } => {
            let window = posting.window(*to, window);
            own_post::text(platform, window, *to, text, stop_key, posting)
        }
        Step::Key {
            presses,
            on: Some(to),
            ..
        } => {
            let window = posting.window(*to, window);
            own_post::keys(platform, window, *to, presses, stop_key, posting.rules)
        }
        Step::Type { on: None, .. } => Err(keyboard(desktop, "`type`")),
        Step::Key { on: None, .. } => Err(keyboard(desktop, "`key`")),
    }
}

/// Why background mode answers `command` on the person's desktop with
/// `needs_drive`, or None when it does not. `read` reads the element of a
/// number as it is now. It says what `perform`, `choose::offered` and
/// `window::background` say, in their words: a test holds it to them. Auto
/// mode chooses the way of a line by it, and `askable` who is asked.
pub(super) fn beyond(
    command: &Command,
    read: &mut dyn FnMut(u32) -> Result<Element, Error>,
) -> Result<Option<&'static str>, Error> {
    Ok(match command {
        Command::Click {
            target: Target::Point { .. },
            ..
        }
        | Command::Scroll {
            target: Some(Target::Point { .. }),
            ..
        } => Some("only the pointer reaches a point"),
        Command::Click {
            target: Target::Element(id),
            button,
            double,
            modifiers,
        } => {
            if !plain_click(*button, *double, *modifiers) {
                Some("only a plain left click is a press")
            } else if !read(*id)?.capabilities.press {
                Some("the element has no press action")
            } else {
                None
            }
        }
        Command::Scroll {
            target: Some(Target::Element(id)),
            ..
        } => (!read(*id)?.capabilities.scroll).then_some("the element has no scroll action"),
        Command::Set { element, .. } => match read(*element)? {
            field if field.capabilities.typed => Some("only the keyboard sets it"),
            list if list.lists_when_open() => Some("only a click opens the list"),
            _ => None,
        },
        Command::Move { .. } => Some("`move` moves the pointer"),
        Command::Hold { .. } | Command::Release { .. } => Some(HOLDS),
        Command::Drag { .. } => Some("`drag` moves the pointer"),
        Command::Type { .. } => Some("`type` uses the keyboard"),
        Command::Key { .. } => Some("`key` uses the keyboard"),
        Command::Window {
            change: WindowChange::Front,
        } => Some("`window front` takes the window in front and the keyboard"),
        Command::Window {
            change:
                WindowChange::Move { .. }
                | WindowChange::Resize { .. }
                | WindowChange::Minimize
                | WindowChange::Maximize
                | WindowChange::Restore,
        } => Some("a `window` line changes what the person sees on their desktop"),
        Command::Open { .. } => Some("what `open` opens comes to the front and takes the keyboard"),
        Command::Close { .. } => Some(CLOSES),
        Command::Clipboard {
            does: Clip::Set(_) | Clip::Clear,
        } => Some(super::clipboard::CHANGES),
        // `names` has given a line that names its element the number of it.
        // No mode turns the wheel at nothing, so drive mode is no way out.
        Command::Named(_)
        | Command::Scroll { target: None, .. }
        | Command::Clipboard { does: Clip::Get }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Shape(_)
        | Command::Clear
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Upload { .. }
        | Command::Confirm { .. } => None,
    })
}

/// `needs_drive` for a line the safety gate stopped that `beyond` says
/// background mode does not run on the person's desktop, whatever they
/// answer: nobody is asked about it. `named` is each element the line
/// names, as it was read for its checks.
///
/// On the agent's own desktop background mode does more, and what it never
/// does there was answered before the gate (`own_input::performs`).
pub(super) fn askable(frame: Frame, command: &Command, named: &[Spot]) -> Result<(), Error> {
    match (frame.mode, frame.desktop) {
        (Mode::Background, Desktop::Person) => {}
        (Mode::Background, Desktop::Own)
        | (Mode::DryRun | Mode::Guide | Mode::Auto | Mode::Drive, _) => {
            return Ok(());
        }
    }
    let mut read = |id| {
        let spot = named.iter().find(|spot| spot.element.id == id);
        let spot = spot.expect("`admit` read every element the line names");
        Ok(spot.element.clone())
    };
    let why = beyond(command, &mut read)?;
    why.map_or(Ok(()), |why| Err(needs_drive(frame.desktop, why)))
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
