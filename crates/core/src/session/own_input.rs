//! Posted input: what background mode does on the agent's own desktop for
//! a click no accessibility action performs, `type` and a plain `key`.
//!
//! That desktop has no pointer and no keyboard: real input reaches the
//! person's desktop only. So these lines go to one window as messages
//! (`Platform::post`), and the rules are:
//!
//! 1. Where typed text goes. Nothing holds keyboard focus there, so `type`
//!    and `key` go to the typing target: the element the last `focus #N`
//!    line named. On that desktop `focus` asks nothing of the platform and
//!    only notes the element, which must say it can take focus. The target
//!    is an element of one snapshot, as every ref is: the next `observe`
//!    forgets it, and a batch that types after it names it again. With no
//!    target the line is `refused` and says so. A platform posts keys to
//!    the window that is the element itself, and answers `unsupported` for
//!    an element drawn by its parent, which has none.
//! 2. What the gate judges. The typing target stands where the focused
//!    element stands on the person's desktop: it is read again when the
//!    line runs, and the same gate judges it, so a password field waits
//!    for a yes, as does Enter, a space or a line break on a control named
//!    with a risk word, and a risk shortcut. A click is judged on the
//!    element it names or the one at its point, as in drive mode. `admit`
//!    does all of it before a `Step` exists, so nothing is posted first.
//! 3. The click. `click #N` presses through the accessibility action when
//!    the element has one. When it has none, the click is posted at the
//!    element's middle; `click X,Y` is posted at the pixel, which `point`
//!    has held to the window and its picture as in every mode. Only a
//!    plain left click is posted: another button, a double click and a
//!    click with a modifier are `needs_drive`.
//! 4. Reading back. A posted message is queued, not answered: a line is
//!    done when the platform has queued it, and an app may still ignore
//!    it. What it did shows in the batch's look at the window (`change`),
//!    and in the next `observe`, which is what a caller checks a typed
//!    text against before it presses anything that uses the text.
//! 5. What stays refused, with nothing posted: `move`, `drag`, a `scroll`
//!    that names a point or nothing, and a key with a modifier, which a
//!    posted key cannot hold down. All are `needs_drive`.
//! 6. Never on the person's desktop. Only a session whose desktop is
//!    `Desktop::Own` gets here, and that is a background session.
//! 7. Speed. A text goes to the platform `CHUNK` characters to a call,
//!    with a look at the stop key between two calls, and no pause: the
//!    platform reads the target again for each call, which a busy app
//!    answers late, and no run showed that more is needed. A line that
//!    fails part way says how many characters were posted. The Windows
//!    crate's `post` says what a run showed.

use std::iter;

use super::admit;
use super::background::needs_drive;
use super::drive;
use super::fresh;
use super::own_desktop::no_window;
use super::point::{Frame, Place};
use super::stop_key::StopKey;
use crate::actions::{Command, KeyPress};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::perception::{Element, Snapshot};
use crate::platform::{ElementHandle, Platform, Posted, WindowHandle};

/// How many characters of a `type` line go to the platform in one call.
// shortcut: a constant; make it a setting when an app needs another size.
const CHUNK: usize = 100;

/// The element a `type` or `key` line (`verb`) acts on, which the safety
/// gate judges: the one that holds keyboard focus, or on the agent's own
/// desktop the typing target, read again and with the handle its keys are
/// posted to. `presses` are those of a `key` line.
///
/// There, a key with a modifier is `needs_drive` before anything is read,
/// so nobody is asked about a line that cannot run, and a line with no
/// target is `refused`.
pub(super) fn keys_to(
    platform: &mut dyn Platform,
    frame: Frame,
    snapshot: Option<&Snapshot>,
    presses: &[KeyPress],
    verb: &str,
) -> Result<(Element, Option<ElementHandle>), Error> {
    match frame.desktop {
        Desktop::Person => Ok((admit::focused(platform, frame, verb)?, None)),
        Desktop::Own => {
            frame.window.ok_or_else(no_window)?;
            plain(presses)?;
            let id = frame.typing.ok_or_else(|| {
                Error::new(
                    ErrorCode::Refused,
                    format!(
                        "on the agent's own desktop nothing holds the keyboard, so {verb} goes \
                         to the element a `focus` line named, and none has named one since the \
                         last observe; put `focus #N` before this line, with the number of the \
                         field"
                    ),
                )
            })?;
            let target = fresh::named(platform, snapshot, id)?;
            Ok((target.element, Some(target.handle)))
        }
    }
}

/// The typing target once `command` has run in a session on `desktop`.
pub(super) const fn target_after(
    desktop: Desktop,
    command: &Command,
    typing: Option<u32>,
) -> Option<u32> {
    let (Desktop::Own, Command::Focus { element }) = (desktop, command) else {
        return typing;
    };
    Some(*element)
}

/// `needs_drive` when one of `presses` holds a modifier: a posted key
/// changes no keyboard state, which is where an app reads a modifier from.
fn plain(presses: &[KeyPress]) -> Result<(), Error> {
    let held = presses
        .iter()
        .find(|press| !press.combo.modifiers.is_empty());
    held.map_or(Ok(()), |press| {
        let combo = press.combo;
        Err(needs_drive(
            Desktop::Own,
            &format!("`{combo}` holds a modifier key down, and a key posted to a window cannot"),
        ))
    })
}

/// Posts a click at `on`: the pixel, or the middle of the element. `plain`
/// says that it is a single left click with no modifier.
pub(super) fn click(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    on: &Place,
    plain: bool,
) -> Result<(), Error> {
    if !plain {
        return Err(needs_drive(
            Desktop::Own,
            "only a plain left click is posted to a window: no other button, no double click \
             and no modifier key",
        ));
    }
    let (x, y) = match on {
        Place::Point(at) => (at.x, at.y),
        Place::Element(spot) => {
            let aim = drive::middle(spot)?;
            (aim.x, aim.y)
        }
    };
    platform.post(window.ok_or_else(no_window)?, &Posted::Click { x, y })
}

/// Posts `text` to the typing target `to`, `CHUNK` characters to a call,
/// with a look at the stop key before each call after the first: a stop
/// ends the line there, and what was posted stays posted. A line break
/// written as two characters is one, as in drive mode.
pub(super) fn text(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    to: ElementHandle,
    text: &str,
    stop_key: &mut StopKey,
) -> Result<(), Error> {
    let window = window.ok_or_else(no_window)?;
    let characters: Vec<char> = text.replace("\r\n", "\n").chars().collect();
    for (index, chunk) in characters.chunks(CHUNK).enumerate() {
        if index > 0 {
            stop_key.check(platform)?;
        }
        let text = chunk.iter().collect();
        let posted = platform.post(window, &Posted::Text { to, text });
        posted.map_err(|error| match index * CHUNK {
            0 => error,
            sent => Error::new(
                error.code,
                format!(
                    "the first {sent} of the {} characters were posted, and then: {}",
                    characters.len(),
                    error.message
                ),
            ),
        })?;
    }
    Ok(())
}

/// Posts each of `presses` to the typing target `to`, as often as it
/// repeats. Nothing is posted when one of them holds a modifier.
pub(super) fn keys(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    to: ElementHandle,
    presses: &[KeyPress],
) -> Result<(), Error> {
    plain(presses)?;
    let window = window.ok_or_else(no_window)?;
    presses
        .iter()
        .flat_map(|press| iter::repeat_n(press.combo.key, usize::from(press.repeat)))
        .try_for_each(|key| platform.post(window, &Posted::Key { to, key }))
}
