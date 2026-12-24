//! Part way through a `type` or `key` line.

use super::ask::{self, Asking};
use super::own_input;
use super::point::Frame;
use crate::actions::Command;
use crate::error::{Error, ErrorCode};
use crate::perception::{Element, Snapshot};
use crate::platform::Platform;
use crate::safety::{self, Decision, RiskRules};

/// What `again` gives a line to call: it judges the rest of the line, and
/// gives the element the keys go to now, when there is one.
pub(super) type Again<'a> =
    dyn FnMut(&mut dyn Platform, &Command) -> Result<Option<Element>, Error> + 'a;

/// The call a line makes before a character that follows something that
/// can move the keyboard: drive mode for `type` and `key`, and a session
/// on the agent's own desktop for the text of a `type` line.
pub(super) fn again<'a>(
    frame: Frame,
    snapshot: Option<&'a Snapshot>,
    rules: &'a RiskRules,
    asking: Asking,
) -> impl FnMut(&mut dyn Platform, &Command) -> Result<Option<Element>, Error> + 'a {
    move |platform, rest| rejudge(platform, (frame, snapshot), rules, asking, rest)
}

/// Part way through a `type` or `key` line, before a character that
/// follows something that can move the keyboard: the element the keys go
/// to now is judged as a fresh line `rest`, the rest of the line, would
/// be, and the person is asked when the gate says so. That element is the
/// one that has the keyboard, and on the agent's own desktop the typing
/// target, read again (`own_input::keys_to`). Gives that element.
fn rejudge(
    platform: &mut dyn Platform,
    (frame, snapshot): (Frame, Option<&Snapshot>),
    rules: &RiskRules,
    asking: Asking,
    rest: &Command,
) -> Result<Option<Element>, Error> {
    let read = |platform: &mut dyn Platform| {
        own_input::keys_to(platform, frame, snapshot, rest, rules)
            .map(|read| read.map(|(element, _)| element))
    };
    // A line that is no `type` and no `key` has nothing to judge here.
    let Some(mut element) = read(platform)? else {
        return Ok(None);
    };
    if let Decision::Confirm(reason) = safety::check(rest, Some(&element), None, rules) {
        ask::approval(platform, asking, rest, (Some(&element), None), &reason)?;
        let Some(now) = read(platform)? else {
            return Ok(None);
        };
        let facts = |one: &Element| (one.role, one.name.clone(), one.state.password, one.bounds);
        if facts(&now) != facts(&element) {
            return Err(Error::new(
                ErrorCode::StaleRef,
                "the element that has the keyboard is no longer the one the person at the \
                 machine approved, so the rest of the line did not run; observe again",
            ));
        }
        element = now;
    }
    if element.state.enabled {
        return Ok(Some(element));
    }
    Err(Error::new(
        ErrorCode::Refused,
        "the focused element is disabled",
    ))
}
