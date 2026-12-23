//! No key and no click for an element behind an open menu.
//!
//! An open menu takes the keys and the clicks of its app, whichever
//! window and element they were sent to (`platform::Menu`). The gate
//! judges the element a line names, so a line that went on would be
//! judged on one thing and act on another: Enter posted for a text field
//! chose the menu's highlighted item, and a letter the item with that
//! access key, whatever its name. So while a menu is open:
//!
//! 1. `type` and `key` are `refused`, for every element, the menu's own
//!    too: nothing here says which item a key would choose.
//! 2. A click, and in drive mode whatever else moves the pointer, is
//!    `refused` unless the element it names is in a window that is itself
//!    an open menu. A point names no element, so it is refused too, and so
//!    is a posted drag, whose release a menu takes for a choice.
//! 3. An accessibility action is not refused: it acts on the element it
//!    names, which is the one the gate judged. On Windows, with a menu
//!    open, `set` filled a field, `toggle` ticked a box and a press closed
//!    a pane, and the menu stayed as it was. `collapse` on the menu's
//!    root is one of them, and is how a menu is closed without a choice.
//!
//! The platform is asked before the gate (`admits`), so the person is not
//! asked about a line that cannot run, and again before every post
//! (`clear`), as the watch window is: a menu that opened since refuses too.
//! This holds on both desktops and for real input as for posted.

use super::own_input;
use super::point::Frame;
use crate::actions::{Command, Target};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Element, Snapshot};
use crate::platform::{Menu, Platform, WindowHandle};

/// What a line is refused with while a menu is open.
const OPEN: &str = "a menu is open, and an open menu takes every key and every click of its app, \
     whatever element a line names: until it is closed only a `click` on one of the menu's own \
     items runs, and what does not use the keyboard or the pointer (`set`, a `click` on an \
     element that lists `click`). Nothing was posted and nobody was asked. Observe again: the \
     menu's elements come first. `collapse` on its first line, the one with the role `menu`, \
     closes it and chooses nothing";

/// `refused` when a menu would take what `window` is about to be sent. A
/// menu's own window may be sent a click; keys and a posted drag (`none`)
/// go to no window while a menu is open. Asked of the platform right now.
pub(super) fn clear(
    platform: &mut dyn Platform,
    window: WindowHandle,
    none: bool,
) -> Result<(), Error> {
    match (platform.menu(window)?, none) {
        (Menu::Closed, true | false) | (Menu::Itself, false) => Ok(()),
        (Menu::Itself, true) | (Menu::Over, true | false) => {
            Err(Error::new(ErrorCode::Refused, OPEN))
        }
    }
}

/// What a line sends that a menu would take: keys (true), or the pointer
/// to each of these targets. None for a line that sends neither.
fn sends(command: &Command) -> Option<(bool, Vec<Target>)> {
    match command {
        Command::Named(named) => sends(named.line()),
        Command::Type { .. } | Command::Key { .. } => Some((true, Vec::new())),
        Command::Click { target, .. } | Command::Move { target } => Some((false, vec![*target])),
        Command::Drag { from, to } => Some((false, vec![*from, *to])),
        Command::Scroll { target, .. } => Some((false, target.iter().copied().collect())),
        Command::Set { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => None,
    }
}

/// `clear`, for `command` as a whole, before the safety gate. `element` is
/// the one the gate is about to judge. A line that neither posts nor moves
/// the pointer in this mode asks nothing of the platform: in background
/// mode only what the agent's own desktop posts does (`own_input::posted`).
pub(super) fn admits(
    platform: &mut dyn Platform,
    frame: Frame,
    snapshot: Option<&Snapshot>,
    command: &Command,
    element: Option<&Element>,
) -> Result<(), Error> {
    let sent = match (frame.desktop, frame.mode) {
        (Desktop::Person | Desktop::Own, Mode::Background) => {
            own_input::posted(frame.desktop, command, element)
        }
        (Desktop::Person | Desktop::Own, Mode::Drive | Mode::DryRun) => true,
    };
    let (Some(session), Some((keys, targets)), true) = (frame.window, sends(command), sent) else {
        return Ok(());
    };
    // The window an element is in: one the session's window owns, or it.
    let of = |id: u32| snapshot.and_then(|snapshot| snapshot.owned(id));
    let window = |id: Option<u32>| id.and_then(of).map_or(session, |(owned, _)| owned);
    if keys {
        return clear(platform, window(frame.typing), true);
    }
    let drags = frame.mode == Mode::Background && matches!(command, Command::Drag { .. });
    targets.iter().try_for_each(|target| {
        let id = match target {
            Target::Element(id) => Some(*id),
            Target::Point { .. } => None,
        };
        clear(platform, window(id), drags)
    })
}

/// `clear`, before one event of a drive line: for its keys, or for the
/// pointer on its way to each of `aims`, the windows the line's elements
/// are in (None for the session's own), and to a point when `points`.
pub(super) fn drive(
    platform: &mut dyn Platform,
    session: WindowHandle,
    aims: impl Iterator<Item = Option<WindowHandle>>,
    (points, keys): (bool, bool),
) -> Result<(), Error> {
    if keys || points {
        clear(platform, session, keys)?;
    }
    aims.into_iter()
        .try_for_each(|owned| clear(platform, owned.unwrap_or(session), false))
}
