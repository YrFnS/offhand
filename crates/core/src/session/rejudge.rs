//! Part way through a drive `type` or `key` line.

use super::admit;
use super::ask::{self, Asking};
use super::point::Frame;
use crate::actions::Command;
use crate::error::{Error, ErrorCode};
use crate::perception::Element;
use crate::platform::Platform;
use crate::safety::{self, Decision, RiskRules};

/// The call drive mode makes before a character that follows something
/// that can move the keyboard.
pub(super) fn again<'a>(
    frame: Frame,
    rules: &'a RiskRules,
    asking: Asking,
) -> impl FnMut(&mut dyn Platform, &Command) -> Result<(), Error> + 'a {
    move |platform, rest| rejudge(platform, frame, rules, asking, rest)
}

/// Drive mode, part way through a `type` or `key` line, before a character
/// that follows something that can move the keyboard: the element that has
/// it now is judged as a fresh line `rest`, the rest of the line, would be,
/// and the person is asked when the gate says so.
fn rejudge(
    platform: &mut dyn Platform,
    frame: Frame,
    rules: &RiskRules,
    asking: Asking,
    rest: &Command,
) -> Result<(), Error> {
    let verb = if matches!(rest, Command::Type { .. }) {
        "`type`"
    } else {
        "`key`"
    };
    let mut element = admit::focused(platform, frame, verb)?;
    if let Decision::Confirm(reason) = safety::check(rest, Some(&element), None, rules) {
        ask::approval(platform, asking, rest, (Some(&element), None), &reason)?;
        let now = admit::focused(platform, frame, verb)?;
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
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        "the focused element is disabled",
    ))
}
