//! `toggle`, `check`, `uncheck`, `expand`, `collapse` and `select`: an
//! accessibility action on an element's own state, in background and in
//! drive mode alike, or none when the element already is as the line asks.

use std::time::Duration;

use super::admit::{self, Step};
use super::fresh::{self, Spot};
use crate::actions::StateVerb;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::perception::Element;
use crate::platform::{ElementAction, Platform};

/// The most toggles one `check` or `uncheck` sends. A box with a third,
/// mixed state goes round all three, so from any of them the one asked for
/// is two toggles away at most.
const TOGGLES: u32 = 2;

/// `unsupported` when `element` does not offer the action `verb` goes
/// through, in every mode. `admit` asks this before the safety gate, so
/// nobody is asked to approve a line that cannot run.
pub(super) fn offered(element: &Element, verb: StateVerb) -> Result<(), Error> {
    let can = element.capabilities;
    let (capable, offers) = match verb {
        StateVerb::Toggle | StateVerb::Check | StateVerb::Uncheck => (can.toggle, "toggle"),
        StateVerb::Expand | StateVerb::Collapse => (can.expand, "expand or collapse"),
        StateVerb::Select => (can.select, "select"),
    };
    if capable {
        return Ok(());
    }
    let (id, word) = (element.id, verb.word());
    Err(Error::new(
        ErrorCode::Unsupported,
        format!("#{id} offers no {offers} action, so `{word}` cannot run on it"),
    ))
}

/// What `verb` comes to on the element as it was read just now, which
/// offers the action (see `offered`).
///
/// `check`, `uncheck`, `expand` and `collapse` say how the element is to be
/// left, so they act only on one that reads otherwise. An element that
/// reads as neither state is in between, as a box in a third, mixed state
/// and a branch that is partly expanded: all four act on that one too,
/// since each names where it ends.
pub(super) fn step<'a>(spot: Spot, verb: StateVerb) -> Result<Step<'a>, Error> {
    offered(&spot.element, verb)?;
    let (state, handle) = (spot.element.state, spot.handle);
    let act = |action| Step::Act { handle, action };
    Ok(match verb {
        StateVerb::Toggle => act(ElementAction::Toggle),
        StateVerb::Select => act(ElementAction::Select),
        StateVerb::Check if state.checked == Some(true) => Step::Already,
        StateVerb::Uncheck if state.checked == Some(false) => Step::Already,
        StateVerb::Check => Step::Check {
            on: spot,
            checked: true,
        },
        StateVerb::Uncheck => Step::Check {
            on: spot,
            checked: false,
        },
        StateVerb::Expand if state.expanded == Some(true) => Step::Already,
        StateVerb::Collapse if state.expanded == Some(false) => Step::Already,
        StateVerb::Expand => act(ElementAction::Expand),
        StateVerb::Collapse => act(ElementAction::Collapse),
    })
}

/// `check` or `uncheck` on the box `on`, which read otherwise just now:
/// toggles it, `TOGGLES` times at most, and is done only when the box
/// reads as `checked` says.
///
/// An app can take a moment to show what a toggle did, and a second toggle
/// sent meanwhile would undo the first. So after each toggle the box is
/// read until it shows another state than before, as often as a batch
/// looks for a change of its window and once at least
/// (`limits.change_looks`), sleeping `limits.change_pause_millis` through
/// `wait` between two reads. A toggle that shows nothing is the last one.
///
/// What the line's checks held of the box holds of each read of it too. A
/// box that reads as another element than the snapshot listed is
/// `stale_ref`, also when it reads as asked: nothing says the line's box
/// is. And a toggle after the first goes out only to a box that is still
/// enabled and still offers the action, or the line fails as its checks
/// would have failed it.
///
/// `unsupported`, with the state the box is in, when that is not the one
/// asked for after the last toggle. A read that fails fails the line with
/// its own code: the box was toggled, and nothing says how it is.
pub(super) fn check(
    platform: &mut dyn Platform,
    on: &Spot,
    checked: bool,
    limits: &Limits,
    wait: &mut dyn FnMut(&mut dyn Platform, Duration) -> Result<(), Error>,
) -> Result<(), Error> {
    let verb = if checked {
        StateVerb::Check
    } else {
        StateVerb::Uncheck
    };
    let (id, word) = (on.element.id, verb.word());
    let pause = Duration::from_millis(u64::from(limits.change_pause_millis));
    let sent = |toggles: u32| match toggles {
        1 => "1 toggle".to_owned(),
        _ => format!("{toggles} toggles"),
    };
    let stopped = |toggles: u32, error: Error| {
        let after = sent(toggles);
        error.context(format!("`{word}` sent #{id} {after} and stopped there"))
    };
    // The box as it was read last: by the line's checks, then here.
    let mut seen = on.element.clone();
    let mut toggles = 0;
    while toggles < TOGGLES && seen.state.checked != Some(checked) {
        if toggles > 0 {
            let may = offered(&seen, verb).and_then(|()| admit::enabled(&seen));
            may.map_err(|error| stopped(toggles, error))?;
        }
        let before = seen.state.checked;
        platform.act(on.handle, &ElementAction::Toggle)?;
        toggles += 1;
        for look in 0..limits.change_looks.max(1) {
            if look > 0 {
                wait(platform, pause)?;
            }
            let read = platform.element(on.handle).map_err(|error| {
                let after = sent(toggles);
                error.context(format!(
                    "#{id} could not be read back after {after}, so nothing says whether \
                     `{word}` took"
                ))
            })?;
            fresh::still(&on.element, &read).map_err(|error| stopped(toggles, error))?;
            seen = fresh::element(id, on.element.depth, read);
            if seen.state.checked != before {
                break;
            }
        }
        if seen.state.checked == before {
            break;
        }
    }
    let now = seen.state.checked;
    if now == Some(checked) {
        return Ok(());
    }
    let state = match now {
        Some(true) => "checked",
        Some(false) => "unchecked",
        None => "neither checked nor unchecked",
    };
    let after = sent(toggles);
    Err(Error::new(
        ErrorCode::Unsupported,
        format!("#{id} is {state} after {after}, so `{word}` did not take; observe again"),
    ))
}
