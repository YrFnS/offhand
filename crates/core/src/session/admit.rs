//! The checks every line passes, in every mode, before it may act.

use std::time::Duration;

use super::ask::{self, Asking};
use super::fresh::{self, Spot};
use super::point::{Frame, Place, Points};
use super::state;
use super::{background, own_input};
use crate::actions::{Button, Command, Direction, KeyPress, Modifiers, Target, WindowChange};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Capabilities, Element, Role, Snapshot};
use crate::platform::{ElementAction, ElementHandle, OpenTarget, Platform};
use crate::safety::{self, Decision, RiskRules};

/// A line that passed every check. `admit` is the only place one is made,
/// so nothing reaches the platform around the safety gate.
#[derive(Debug)]
pub(super) enum Step<'a> {
    Click {
        on: Place,
        button: Button,
        double: bool,
        modifiers: Modifiers,
    },
    Move {
        to: Place,
    },
    Drag {
        from: Place,
        to: Place,
    },
    Scroll {
        /// None names no place. Background and drive mode refuse it: the
        /// wheel would turn wherever the pointer is.
        on: Option<Place>,
        direction: Direction,
        amount: u32,
    },
    /// `on`, for both: the element the keys are posted to on the agent's
    /// own desktop (see `own_input`). None on the person's, where they go
    /// to whatever holds keyboard focus.
    Type {
        text: &'a str,
        on: Option<ElementHandle>,
    },
    Key {
        presses: &'a [KeyPress],
        on: Option<ElementHandle>,
    },
    /// `set`, `focus` or a change of an element's state: one accessibility
    /// action, in background and drive.
    Act {
        handle: ElementHandle,
        action: ElementAction,
    },
    /// `set` as a person does it, in drive mode (see `choose` and `fill`).
    SetByHand {
        on: Spot,
        value: &'a str,
    },
    /// `check` or `uncheck` on a box that reads otherwise: toggles, and a
    /// look at the box after each, until it is `checked` (see `state`).
    Check {
        on: Spot,
        checked: bool,
    },
    /// The element already is as the line asks: nothing is left to do.
    Already,
    /// A `window` line: a change of the session's own window (see `window`).
    Window(WindowChange),
    /// `open`: the kind of thing the line names. Nothing has looked yet
    /// whether it is there; the platform does, in drive mode and in
    /// background mode on the agent's own desktop.
    Open(OpenTarget),
    Wait(Duration),
    /// A `confirm` line the person at the machine said yes to: nothing is
    /// left to do, and the batch goes on.
    Approved,
}

const AFTER_A_MOVER: &str = "a character after a tab, a line break or a key that can move the \
     keyboard goes to the element that has it by then, which a dry run cannot see";

/// What a line acts on, as the platform described it just now.
struct Seen {
    /// The element that holds keyboard focus, for `type` and `key`.
    focused: Option<Element>,
    /// Its handle, when it is the typing target of the agent's own desktop.
    typing: Option<ElementHandle>,
    /// Each element the line names, in the order it names them.
    named: Vec<Spot>,
    /// Each point the line names, and what a press there lands on.
    points: Points,
}

/// The role, the name and the password state of an element the gate judged.
type Judged<'a> = Option<(Role, &'a str, bool)>;

/// What a yes stands for: each element the gate judged, as the person was
/// asked about it. A named element is known by its handle; a focused one
/// has none, so its place on screen stands in, and another field with the
/// same role and name is another element. The element at a point has no
/// handle either, since a platform reads it by the point alone, so its
/// place on screen stands in for it too: another with the same role and
/// name that took the point while the question was open is another
/// element, and none there is not the same as one.
fn approved_for<'a>(
    seen: &'a Seen,
    command: &Command,
) -> ([Judged<'a>; 2], Option<Option<Bounds>>, Vec<Option<Bounds>>) {
    let place = seen.focused.as_ref().map(|focused| focused.bounds);
    let facts =
        |element: &'a Element| (element.role, element.name.as_str(), element.state.password);
    let (element, end) = seen.judged(command);
    let judged = [element.map(facts), end.map(facts)];
    (judged, place, seen.points.places())
}

impl Seen {
    /// The element at `target`, as it was read.
    fn at(&self, target: &Target) -> Option<&Element> {
        match target {
            Target::Element(id) => {
                let read = self.named.iter().find(|spot| spot.element.id == *id);
                read.map(|spot| &spot.element)
            }
            Target::Point { x, y } => self.points.under(*x, *y),
        }
    }

    /// The elements the safety gate judges: the one the line acts on,
    /// which the person is shown, then the one a drag ends on.
    fn judged(&self, command: &Command) -> (Option<&Element>, Option<&Element>) {
        match command {
            Command::Click { target, .. } => (self.at(target), None),
            Command::Drag { from, to } => (self.at(from), self.at(to)),
            Command::Type { .. } | Command::Key { .. } => (self.focused.as_ref(), None),
            Command::Move { .. }
            | Command::Scroll { .. }
            | Command::Set { .. }
            | Command::Focus { .. }
            | Command::State { .. }
            | Command::Window { .. }
            | Command::Open { .. }
            | Command::Wait { .. }
            | Command::Confirm { .. } => (self.named.first().map(|spot| &spot.element), None),
        }
    }
}

/// Reads every element the line acts on: for `type` and `key` the element
/// that holds focus now, whatever the snapshot said, and otherwise each
/// element the line names, which must still be what the snapshot listed. A
/// read the platform cannot answer stops the line: a guess would let it
/// past the gate unjudged. Each point the line names is mapped into the
/// window as it is now (see `point`).
fn see(
    platform: &mut dyn Platform,
    frame: Frame,
    snapshot: Option<&Snapshot>,
    command: &Command,
    rules: &RiskRules,
) -> Result<Seen, Error> {
    let (focused, typing) = own_input::keys_to(platform, frame, snapshot, command, rules)?.unzip();
    let named = named_elements(command)
        .into_iter()
        .map(|id| fresh::named(platform, snapshot, id))
        .collect::<Result<Vec<_>, _>>()?;
    let points = Points::read(platform, frame, command)?;
    Ok(Seen {
        focused,
        typing: typing.flatten(),
        named,
        points,
    })
}

/// The element that holds keyboard focus, which the `verb` line acts on.
/// Focus outside the session's window stops the line before the gate, a
/// risk shortcut too, and asks nobody: drive mode would send the keys to
/// another window, so it refuses the line, and so does a dry run. Background
/// mode posts no keys, so there the answer is the one it gives with focus
/// inside. On the agent's own desktop `own_input::keys_to` answers instead.
pub(super) fn focused(
    platform: &mut dyn Platform,
    frame: Frame,
    verb: &str,
) -> Result<Element, Error> {
    let window = frame.window.ok_or_else(super::own_desktop::no_window)?;
    fresh::focused(platform, window)?.ok_or_else(|| match frame.mode {
        Mode::Background => background::keyboard(frame.desktop, verb),
        Mode::DryRun | Mode::Drive => Error::new(
            ErrorCode::Refused,
            "keyboard focus is outside the session's window, so the keys would go to another one",
        ),
    })
}

/// The ids of the elements a line names, in the order it names them.
pub(super) fn named_elements(command: &Command) -> Vec<u32> {
    let targets = match command {
        Command::Click { target, .. } | Command::Move { target } => vec![*target],
        Command::Drag { from, to } => vec![*from, *to],
        Command::Scroll { target, .. } => target.iter().copied().collect(),
        Command::Set { element, .. }
        | Command::Focus { element }
        | Command::State { element, .. } => vec![Target::Element(*element)],
        Command::Type { .. }
        | Command::Key { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Wait { .. }
        | Command::Confirm { .. } => Vec::new(),
    };
    targets
        .into_iter()
        .filter_map(|target| match target {
            Target::Element(id) => Some(id),
            Target::Point { .. } => None,
        })
        .collect()
}

/// Checks one line against the screen as it is now and the risk rules.
/// `frame` is the session's window and the picture a point is a pixel of,
/// `snapshot` says which elements the line's ids name, and `scroll_amount`
/// is what a `scroll` with no amount turns the wheel by. `asking` is how
/// the person at the machine is asked about a line the gate stops; None,
/// in a dry run, asks nobody and stops the line there.
pub(super) fn admit<'a>(
    platform: &mut dyn Platform,
    frame: Frame,
    snapshot: Option<&Snapshot>,
    command: &'a Command,
    rules: &RiskRules,
    scroll_amount: u32,
    asking: Option<Asking>,
) -> Result<Step<'a>, Error> {
    // 1. Every element the line acts on is read again, and the checks below
    // judge those answers. A line the agent's own desktop never performs
    // stops before that.
    own_input::performs(frame.desktop, command)?;
    let mut seen = see(platform, frame, snapshot, command, rules)?;

    // 2. A change of state the element does not offer is `unsupported`
    // here, before the gate: nobody is asked about a line that cannot run.
    // So is an `open` of what the agent's own desktop does not open.
    let (element, end) = seen.judged(command);
    if let (Command::State { verb, .. }, Some(element)) = (command, element) {
        state::offered(element, *verb)?;
    }
    // Text `open` cannot take is refused here too, with its own code: a yes
    // would open none of it. The gate below and the step at the end read
    // the text with this same function. It comes before what the desktop
    // refuses: the caller mends the text on any desktop, and is then told
    // what this one does not open.
    if let Command::Open { what } = command {
        OpenTarget::of(what)?;
    }
    super::own_desktop::opens(frame.desktop, command)?;
    super::window::offered(frame.desktop, command)?;
    own_input::seen_by_person(platform, frame.desktop, command, element)?;
    super::menu::admits(platform, frame, snapshot, command, element)?;
    super::choose::offered(frame.mode, command, element)?;

    // 3. The safety gate, then the person at the machine when it asks for
    // them. A yes covers this line, this once, and what they were shown:
    // the screen is read again, and an element that is no longer that one
    // stops the line.
    let approved = match safety::check(command, element, end, rules) {
        // A dry run reads no keyboard focus again and posts nothing, so it
        // cannot see where a tab or a key would take the keyboard: it does
        // not say that text after one would run unasked.
        Decision::Allow if asking.is_none() && safety::types_after_a_mover(command) => {
            return Err(Error::new(ErrorCode::NeedsConfirm, AFTER_A_MOVER));
        }
        Decision::Allow => false,
        Decision::Confirm(reason) => {
            let Some(asking) = asking else {
                return Err(Error::new(ErrorCode::NeedsConfirm, reason));
            };
            ask::approval(platform, asking, command, (element, end), &reason)?;
            let now = see(platform, frame, snapshot, command, rules)?;
            if approved_for(&now, command) != approved_for(&seen, command) {
                return Err(Error::new(
                    ErrorCode::StaleRef,
                    "the element the line acts on is no longer the one the person at the \
                     machine approved, so nothing ran; observe again",
                ));
            }
            seen = now;
            true
        }
    };
    let Seen {
        focused,
        typing: on,
        named,
        points,
    } = seen;

    // 4. None of them is disabled.
    if focused.is_some_and(|element| !element.state.enabled) {
        return Err(Error::new(
            ErrorCode::Refused,
            "the focused element is disabled",
        ));
    }
    named.iter().try_for_each(|spot| enabled(&spot.element))?;
    points.none_disabled()?;

    let spot = |id: u32| {
        let read = named.iter().find(|spot| spot.element.id == id);
        read.cloned()
            .expect("check 1 read every element the line names")
    };
    let place = |target: &Target| match target {
        Target::Element(id) => Place::Element(spot(*id)),
        Target::Point { x, y } => Place::Point(points.place(*x, *y)),
    };
    Ok(match command {
        Command::Click {
            target,
            button,
            double,
            modifiers,
        } => Step::Click {
            on: place(target),
            button: *button,
            double: *double,
            modifiers: *modifiers,
        },
        Command::Move { target } => Step::Move { to: place(target) },
        Command::Drag { from, to } => Step::Drag {
            from: place(from),
            to: place(to),
        },
        Command::Scroll {
            target,
            direction,
            amount,
        } => Step::Scroll {
            on: target.as_ref().map(place),
            direction: *direction,
            amount: amount.unwrap_or(scroll_amount),
        },
        Command::Type { text } => Step::Type { text, on },
        Command::Key { presses } => Step::Key { presses, on },
        Command::Set { element, value } => super::choose::step(spot(*element), value)?,
        Command::Focus { element } => act(
            &spot(*element),
            |can| can.focus,
            ElementAction::Focus,
            "take focus",
        )?,
        Command::State { verb, element } => state::step(spot(*element), *verb)?,
        Command::Window { change } => Step::Window(*change),
        Command::Wait { millis } => Step::Wait(Duration::from_millis(u64::from(*millis))),
        Command::Open { what } => Step::Open(OpenTarget::of(what)?),
        // The gate above stops every `confirm` until a person says yes;
        // this arm says the same, so a change there cannot let one through.
        Command::Confirm { .. } if approved => Step::Approved,
        Command::Confirm { .. } => {
            return Err(Error::new(
                ErrorCode::NeedsConfirm,
                "`confirm` waits for a person at the machine",
            ));
        }
    })
}

/// `refused` when `element`, which a line names, is disabled.
pub(super) fn enabled(element: &Element) -> Result<(), Error> {
    if element.state.enabled {
        return Ok(());
    }
    let id = element.id;
    Err(Error::new(ErrorCode::Refused, format!("#{id} is disabled")))
}

pub(super) fn act<'a>(
    spot: &Spot,
    capable: fn(&Capabilities) -> bool,
    action: ElementAction,
    verb: &str,
) -> Result<Step<'a>, Error> {
    if capable(&spot.element.capabilities) {
        Ok(Step::Act {
            handle: spot.handle,
            action,
        })
    } else {
        Err(Error::new(
            ErrorCode::Unsupported,
            format!("#{} cannot {verb}", spot.element.id),
        ))
    }
}
