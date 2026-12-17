//! The checks every line passes, in every mode, before it may act.

use std::time::Duration;

use crate::actions::{Button, Command, Direction, KeyPress, Modifiers, Target};
use crate::error::{Error, ErrorCode};
use crate::perception::{Capabilities, Element, Snapshot};
use crate::platform::{ElementAction, ElementHandle};
use crate::safety::{self, Decision, RiskRules};

/// An element a line acts on, with the handle the platform knows it by.
#[derive(Debug, Clone, Copy)]
pub(super) struct Spot<'a> {
    pub element: &'a Element,
    pub handle: ElementHandle,
}

/// A line that passed every check. `admit` is the only place one is made,
/// so nothing reaches the platform around the safety gate.
#[derive(Debug)]
pub(super) enum Step<'a> {
    Click {
        on: Spot<'a>,
        button: Button,
        double: bool,
        modifiers: Modifiers,
    },
    Move {
        to: Spot<'a>,
    },
    Drag {
        from: Spot<'a>,
        to: Spot<'a>,
    },
    Scroll {
        /// None scrolls wherever the pointer is.
        on: Option<Spot<'a>>,
        direction: Direction,
        amount: u32,
    },
    Type {
        text: &'a str,
    },
    Key {
        presses: &'a [KeyPress],
    },
    /// `set` or `focus`: one accessibility action, in background and drive.
    Act {
        handle: ElementHandle,
        action: ElementAction,
    },
    Wait(Duration),
}

/// The ids of the elements a line names, in the order it names them.
pub(super) fn named_elements(command: &Command) -> Vec<u32> {
    let targets = match command {
        Command::Click { target, .. } | Command::Move { target } => vec![*target],
        Command::Drag { from, to } => vec![*from, *to],
        Command::Scroll { target, .. } => target.iter().copied().collect(),
        Command::Set { element, .. } | Command::Focus { element } => {
            vec![Target::Element(*element)]
        }
        Command::Type { .. }
        | Command::Key { .. }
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

/// Checks one line against the current snapshot and the risk rules.
/// `focus` is the id of the element known to hold keyboard focus, and
/// `scroll_amount` is what a `scroll` with no amount turns the wheel by.
pub(super) fn admit<'a>(
    command: &'a Command,
    snapshot: Option<&'a Snapshot>,
    focus: Option<u32>,
    rules: &RiskRules,
    scroll_amount: u32,
) -> Result<Step<'a>, Error> {
    let spot = |id: u32| {
        let found = snapshot.and_then(|snapshot| {
            Some(Spot {
                element: snapshot.element(id)?,
                handle: snapshot.handle(id)?,
            })
        });
        found.ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidCommand,
                format!("the snapshot has no element #{id}"),
            )
        })
    };

    // 1. Every element the line acts on exists: the ones it names, or for
    // `type` and `key` the focused one, which must be known. A guess there
    // would let a line past the gate unjudged.
    let subjects = match command {
        Command::Type { .. } | Command::Key { .. } => {
            let focused = focus.and_then(|id| spot(id).ok()).ok_or_else(|| {
                Error::new(
                    ErrorCode::StaleRef,
                    "the focused element is not known; `focus` an element first, or observe again",
                )
            })?;
            vec![focused]
        }
        Command::Click { .. }
        | Command::Move { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Set { .. }
        | Command::Focus { .. }
        | Command::Open { .. }
        | Command::Wait { .. }
        | Command::Confirm { .. } => named_elements(command)
            .into_iter()
            .map(spot)
            .collect::<Result<Vec<_>, _>>()?,
    };

    // 2. The safety gate, on the first of them.
    let subject = subjects.first().map(|spot| spot.element);
    match safety::check(command, subject, rules) {
        Decision::Allow => {}
        Decision::Confirm(reason) => return Err(Error::new(ErrorCode::NeedsConfirm, reason)),
    }

    // 3. None of them is disabled.
    if let Some(disabled) = subjects.iter().find(|spot| !spot.element.state.enabled) {
        return Err(Error::new(
            ErrorCode::Refused,
            format!("#{} is disabled", disabled.element.id),
        ));
    }

    let place = |target: &Target| match target {
        Target::Element(id) => spot(*id),
        Target::Point { .. } => Err(Error::new(
            ErrorCode::Unsupported,
            "a point is a screenshot pixel, and screenshots are not built yet; name an element",
        )),
    };
    Ok(match command {
        Command::Click {
            target,
            button,
            double,
            modifiers,
        } => Step::Click {
            on: place(target)?,
            button: *button,
            double: *double,
            modifiers: *modifiers,
        },
        Command::Move { target } => Step::Move { to: place(target)? },
        Command::Drag { from, to } => Step::Drag {
            from: place(from)?,
            to: place(to)?,
        },
        Command::Scroll {
            target,
            direction,
            amount,
        } => Step::Scroll {
            on: target.as_ref().map(place).transpose()?,
            direction: *direction,
            amount: amount.unwrap_or(scroll_amount),
        },
        Command::Type { text } => Step::Type { text },
        Command::Key { presses } => Step::Key { presses },
        Command::Set { element, value } => act(
            spot(*element)?,
            |can| can.set_value,
            ElementAction::SetValue(value.clone()),
            "be set",
        )?,
        Command::Focus { element } => act(
            spot(*element)?,
            |can| can.focus,
            ElementAction::Focus,
            "take focus",
        )?,
        Command::Wait { millis } => Step::Wait(Duration::from_millis(u64::from(*millis))),
        Command::Open { .. } => {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "`open` is not built yet",
            ));
        }
        // The gate above stops every `confirm`; this arm says the same, so
        // a change there cannot let one through.
        Command::Confirm { .. } => {
            return Err(Error::new(
                ErrorCode::NeedsConfirm,
                "`confirm` waits for a person at the machine",
            ));
        }
    })
}

fn act<'a>(
    spot: Spot<'a>,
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
