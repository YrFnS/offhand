//! Part way through a `type` or `key` line.

use super::ask::{self, Asking};
use super::own_input;
use super::point::Frame;
use crate::actions::Command;
use crate::error::{Error, ErrorCode};
use crate::perception::{Element, Role, Snapshot};
use crate::platform::Platform;
use crate::safety::{self, Decision, RiskRules};

/// The look a line takes part way through: the rest of the line, and the
/// element whose yes or whose harmless name still covers that rest, when it is
/// the one that has the keyboard. Gives the element that has it now.
pub(super) type Again<'a> =
    dyn FnMut(&mut dyn Platform, &Command, Option<&Element>) -> Result<Option<Element>, Error> + 'a;

/// The call a line makes before a character that follows something that
/// can move the keyboard: drive mode for `type` and `key`, and a session
/// on the agent's own desktop for the text of a `type` line.
pub(super) fn again<'a>(
    frame: Frame,
    snapshot: Option<&'a Snapshot>,
    rules: &'a RiskRules,
    asking: Asking,
) -> impl FnMut(&mut dyn Platform, &Command, Option<&Element>) -> Result<Option<Element>, Error> + 'a
{
    move |platform, rest, known| {
        rejudge(
            platform,
            (frame, snapshot),
            rules,
            asking.clone(),
            (rest, known),
        )
    }
}

/// Whether what was said of `known` still holds for `now`: the same element,
/// which may have grown with its text. A control a space presses is judged at
/// each press, as another of its name can take its place.
fn still_covers(known: &Element, now: &Element) -> bool {
    let pressed = now.capabilities.press
        || matches!(
            now.role,
            Role::Button
                | Role::Link
                | Role::CheckBox
                | Role::RadioButton
                | Role::ComboBox
                | Role::ListItem
                | Role::MenuItem
                | Role::Tab
                | Role::TreeItem
        );
    let corner = |one: &Element| one.bounds.map(|at| (at.x, at.y));
    !pressed
        && (known.role, &known.name) == (now.role, &now.name)
        && known.state.password == now.state.password
        && corner(known) == corner(now)
}

/// Part way through a `type` or `key` line, before a character that
/// follows something that can move the keyboard: the element the keys go
/// to now is judged as a fresh line `rest`, the rest of the line, would
/// be, and the person is asked when the gate says so. That element is the
/// one that has the keyboard, and on the agent's own desktop the typing
/// target, read again (`own_input::keys_to`). Nobody is asked
/// again about `known`, the one the line was judged on.
fn rejudge(
    platform: &mut dyn Platform,
    (frame, snapshot): (Frame, Option<&Snapshot>),
    rules: &RiskRules,
    asking: Asking,
    (rest, known): (&Command, Option<&Element>),
) -> Result<Option<Element>, Error> {
    let facts = |one: &Element| (one.role, one.name.clone(), one.state.password, one.bounds);
    let read = |platform: &mut dyn Platform| {
        own_input::keys_to(platform, frame, snapshot, rest, rules)
            .map(|read| read.map(|(element, _)| element))
    };
    // A line that is no `type` and no `key` has nothing to judge here.
    let Some(mut element) = read(platform)? else {
        return Ok(None);
    };
    let covered = known.is_some_and(|known| still_covers(known, &element));
    if let Decision::Confirm(reason) = safety::check(rest, Some(&element), None, rules)
        && !covered
    {
        ask::approval(platform, asking, rest, (Some(&element), None), &reason)?;
        let Some(now) = read(platform)? else {
            return Ok(None);
        };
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
