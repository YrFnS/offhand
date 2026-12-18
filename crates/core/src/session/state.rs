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
/// to be left, so they act only on one that reads otherwise, and on one
/// that does not say how it is they are `refused`: acting blind could undo
/// what the line asks for.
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
    // Whether the element offers the action, under which name, the action,
    // and for a verb that names an end state: how it reads now, the state
    // asked for and the word for it.
    let (capable, offers, action, wanted) = match verb {
        StateVerb::Toggle => (can.toggle, "toggle", ElementAction::Toggle, None),
        StateVerb::Check => (
            can.toggle,
            "toggle",
            ElementAction::Toggle,
            Some((state.checked, true, "checked")),
        ),
        StateVerb::Uncheck => (
            can.toggle,
            "toggle",
            ElementAction::Toggle,
            Some((state.checked, false, "checked")),
        ),
        StateVerb::Expand => (
            can.expand,
            "expand or collapse",
            ElementAction::Expand,
            Some((state.expanded, true, "expanded")),
        ),
        StateVerb::Collapse => (
            can.expand,
            "expand or collapse",
            ElementAction::Collapse,
            Some((state.expanded, false, "expanded")),
        ),
        StateVerb::Select => (can.select, "select", ElementAction::Select, None),
    };
    let verb = verb.word();
    if !capable {
        return Err(Error::new(
            ErrorCode::Unsupported,
            format!("#{id} offers no {offers} action, so `{verb}` cannot run on it"),
        ));
    }
    match wanted {
        Some((None, _, word)) => Err(Error::new(
            ErrorCode::Refused,
            format!(
                "#{id} does not say whether it is {word}, so `{verb}` cannot tell whether to \
                 act; nothing ran"
            ),
        )),
        Some((Some(now), asked, _)) if now == asked => Ok(Step::Already),
        Some((Some(_), ..)) | None => Ok(Step::Act {
            handle: spot.handle,
            action,
        }),
    }
}
