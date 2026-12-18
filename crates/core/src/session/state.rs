//! `toggle`, `check`, `uncheck`, `expand`, `collapse` and `select`: one
//! accessibility action on an element's own state, in background and in
//! drive mode alike, or none when the element already is as the line asks.

use super::admit::Step;
use super::fresh::Spot;
use crate::actions::StateVerb;
use crate::error::{Error, ErrorCode};
use crate::platform::ElementAction;

/// What `verb` comes to on the element as it was read just now.
///
/// `unsupported` when the element does not offer the action, in every
/// mode. `check`, `uncheck`, `expand` and `collapse` say how the element is
/// to be left, so they act only on one that reads otherwise. An element
/// that offers the action and reads as neither state is in between, as a
/// branch that is partly expanded: `expand` and `collapse` act on that one
/// too, since each names where it ends. On a box that does not say whether
/// it is checked, `check` and `uncheck` are `refused`: acting blind could
/// undo what the line asks for.
///
/// shortcut: one toggle is taken to check or uncheck, which a box with a
/// third, mixed state need not obey; upgrade to reading the box back and
/// toggling once more when such a box is met.
pub(super) fn step<'a>(spot: &Spot, verb: StateVerb) -> Result<Step<'a>, Error> {
    let (id, state, can) = (
        spot.element.id,
        spot.element.state,
        spot.element.capabilities,
    );
    let (capable, offers) = match verb {
        StateVerb::Toggle | StateVerb::Check | StateVerb::Uncheck => (can.toggle, "toggle"),
        StateVerb::Expand | StateVerb::Collapse => (can.expand, "expand or collapse"),
        StateVerb::Select => (can.select, "select"),
    };
    let word = verb.word();
    if !capable {
        return Err(Error::new(
            ErrorCode::Unsupported,
            format!("#{id} offers no {offers} action, so `{word}` cannot run on it"),
        ));
    }
    let act = |action| Step::Act {
        handle: spot.handle,
        action,
    };
    Ok(match verb {
        StateVerb::Toggle => act(ElementAction::Toggle),
        StateVerb::Select => act(ElementAction::Select),
        StateVerb::Check | StateVerb::Uncheck => match state.checked {
            None => {
                return Err(Error::new(
                    ErrorCode::Refused,
                    format!(
                        "#{id} does not say whether it is checked, so `{word}` cannot tell \
                         whether to act; nothing ran"
                    ),
                ));
            }
            Some(now) if now == (verb == StateVerb::Check) => Step::Already,
            Some(_) => act(ElementAction::Toggle),
        },
        StateVerb::Expand if state.expanded == Some(true) => Step::Already,
        StateVerb::Collapse if state.expanded == Some(false) => Step::Already,
        StateVerb::Expand => act(ElementAction::Expand),
        StateVerb::Collapse => act(ElementAction::Collapse),
    })
}
