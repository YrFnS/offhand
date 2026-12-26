//! The checks every line passes, in every mode, before it may act.

use std::time::{Duration, Instant};

use super::ask::{self, Asking};
use super::close::Closing;
use super::fresh::{self, Spot};
use super::front::middle;
use super::names::named_elements;
use super::point::{Frame, Place, Points};
use super::state;
pub(super) use super::step::{Holds, Step};
use super::upload::Uploading;
use super::{background, covered, lasting, own_input, own_mouse};
use crate::actions::{Command, Hold, Target};
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::perception::{Bounds, Capabilities, Element, Role, Snapshot};
use crate::platform::{ElementAction, ElementHandle, OpenTarget, Platform};
use crate::safety::{self, Decision, RiskRules};

/// What a `close` line found, and what the gate says of a line that only the
/// session can judge. Neither is there where nobody looked.
pub(super) type Known<'a> = (Option<&'a Closing>, Option<&'a Uploading>, Option<Decision>);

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
    /// Each point the line names, and what is there.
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
            Command::Click { target, .. }
            | Command::Move {
                target,
                drops: true,
            }
            | Command::Hold {
                what: Hold::Mouse { target, .. },
            } => (self.at(target), None),
            Command::Drag { from, to } => (self.at(from), self.at(to)),
            Command::Type { .. } | Command::Key { .. } | Command::Hold { what: Hold::Key(_) } => {
                (self.focused.as_ref(), None)
            }
            Command::Move { .. }
            | Command::Hold {
                what: Hold::Keys(_),
            }
            | Command::Release { .. }
            | Command::Scroll { .. }
            | Command::Set { .. }
            | Command::Focus { .. }
            | Command::State { .. }
            | Command::Window { .. }
            | Command::Open { .. }
            | Command::Close { .. }
            | Command::Upload { .. }
            | Command::Clipboard { .. }
            | Command::Shape(_)
            | Command::Clear
            | Command::Wait { .. }
            | Command::WaitFor { .. }
            | Command::Named(_)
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
    let mut named = named_elements(command)
        .into_iter()
        .map(|id| fresh::named(platform, snapshot, id))
        .collect::<Result<Vec<_>, _>>()?;
    for spot in &mut named {
        let Ok(aim) = middle(spot) else { continue };
        let at = (aim.x, aim.y);
        let judged = Some(spot.element.name.as_str());
        spot.risky_there = covered::risky_at(snapshot, rules, at, judged);
        spot.texts = covered::texts_in(snapshot, rules, at, spot.element.id);
    }
    let points = Points::read(platform, frame, command, (snapshot, rules))?;
    Ok(Seen {
        focused,
        typing: typing.flatten(),
        named,
        points,
    })
}

/// Checks one line against the screen as it is now and the risk rules.
/// `frame` is the session's window and the picture a point is a pixel of,
/// `snapshot` says which elements the line's ids name, and `scroll_amount`
/// is what a `scroll` with no amount turns the wheel by. `limits` are for
/// what only the element tells of a line, with what is `Known`. `asking` is
/// how the person at the machine is asked about a line the gate stops; None,
/// in a dry run, asks nobody and stops the line there.
pub(super) fn admit<'a>(
    platform: &mut dyn Platform,
    frame: Frame,
    snapshot: Option<&Snapshot>,
    command: &'a Command,
    rules: &RiskRules,
    (scroll_amount, limits, (closing, uploading, judged)): (u32, &Limits, Known<'a>),
    asking: Option<Asking>,
) -> Result<Step<'a>, Error> {
    // 1. Every element the line acts on is read again, and judged below as
    // it reads. A line the agent's own desktop never performs stops first.
    own_input::performs(frame.desktop, snapshot, command)?;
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
    super::choose::offered(frame.mode, command, element, limits)?;
    super::hold::offered(command, element)?;

    // 3. The safety gate, then the person at the machine when it asks for
    // them. A yes covers this line, this once, unless they made one to a
    // button that sends last (see `lasting`), and what they were shown:
    // the screen is read again, and an element that is no longer that one
    // stops the line.
    let judged = judged.unwrap_or_else(|| safety::check(command, element, end, rules));
    let approved = match judged {
        // A dry run reads no keyboard focus again and posts nothing, so it
        // cannot see where a tab or a key would take the keyboard: it does
        // not say that text after one would run unasked.
        Decision::Allow if asking.is_none() && safety::types_after_a_mover(command, element) => {
            return Err(Error::new(ErrorCode::NeedsConfirm, AFTER_A_MOVER));
        }
        Decision::Allow => false,
        Decision::Confirm(reason) => {
            let Some(asking) = asking else {
                return Err(Error::new(ErrorCode::NeedsConfirm, reason));
            };
            background::askable(frame, command, &seen.named)?;
            own_mouse::would_land(platform, frame, command, &seen.named, rules)?;
            let spot = seen.named.first();
            let button =
                lasting::button(platform, frame, command, (element, spot), (snapshot, rules));
            // The element was read just above, as for a line nobody is asked about.
            let said =
                |button| asking.lasts(button, Instant::now()) || asking.ahead(platform, button);
            if !button.as_ref().is_some_and(said) {
                ask::approval(platform, asking.clone(), command, (element, end), &reason)?;
                if let Some(button) = button {
                    asking.offer(platform, button);
                }
            }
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
    if let Some(element) = &focused
        && !element.state.enabled
    {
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
        Target::Point { x, y } => points.place(*x, *y),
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
        Command::Move { target, .. } => Step::Move { to: place(target) },
        Command::Hold { what } => Step::Hold(match what {
            Hold::Keys(modifiers) => Holds::Keys(*modifiers),
            Hold::Key(combo) => Holds::Key {
                key: combo.key,
                judged: focused,
            },
            Hold::Mouse { target, button } => Holds::Mouse {
                on: place(target),
                button: *button,
            },
        }),
        Command::Release { what } => Step::Release(*what),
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
        Command::Type { text } => Step::Type {
            text,
            on,
            judged: focused,
        },
        Command::Key { presses } => Step::Key {
            presses,
            on,
            judged: focused,
        },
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
        // Guide mode draws them before any check, and elsewhere they do nothing.
        Command::Shape(_) | Command::Clear => Step::Already,
        // The gate above stops every `confirm` until a person says yes;
        // this arm says the same, so a change there cannot let one through.
        Command::Confirm { .. } if approved => Step::Approved,
        Command::Confirm { .. } => {
            return Err(Error::new(
                ErrorCode::NeedsConfirm,
                "`confirm` waits for a person at the machine",
            ));
        }
        Command::Clipboard { does } => Step::Clipboard(does),
        Command::Close { .. } => Step::Close(closing.ok_or_else(unread)?),
        Command::Upload { .. } => Step::Upload(uploading.ok_or_else(unread)?),
        // `names` has made the one a line with a number and ended the
        // other, so neither comes here.
        Command::Named(_) | Command::WaitFor { .. } => return Err(unread()),
    })
}

fn unread() -> Error {
    let why = "the window was not read for this line, so it did nothing";
    Error::new(ErrorCode::Refused, why)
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
