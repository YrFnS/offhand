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
//! 3. A menu that the app draws itself, as Windows Forms and Chromium do,
//!    takes the keys and no click (`Menu::Keys`), so 1 holds and 2 does
//!    not. `key escape` runs: it closes such a menu and chooses nothing,
//!    and that menu offers no `collapse`.
//! 4. An accessibility action is not refused: it acts on the element it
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
use crate::actions::{Command, Hold, Key, NamedKey, Target};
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

/// The same for a menu that the app draws itself.
const DRAWN: &str = "a menu is open that the app draws itself, and it takes every key of its app, \
     whatever element a line names: until it is closed, of `type` and `key` only `key escape` \
     runs, which closes it and chooses nothing. Nothing was posted and nobody was asked. \
     Observe again: the menu's elements come first, and a `click` on one of them chooses it";

/// What a window is about to be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sends {
    Keys,
    /// The Escape key alone.
    Escape,
    /// A posted drag.
    Drag,
    /// A click, the wheel, or whatever else the pointer does.
    Pointer,
}

impl Sends {
    /// A press of `key`.
    pub(super) const fn key(key: Key) -> Self {
        match key {
            Key::Named(NamedKey::Escape) => Self::Escape,
            Key::Named(_) | Key::Char(_) => Self::Keys,
        }
    }
}

/// `refused` when a menu would take what `window` is about to be sent. A
/// menu's own window may be sent a click; keys and a posted drag go to no
/// window while a menu is open, but for what a menu that the app draws
/// itself leaves alone. Asked of the platform right now.
pub(super) fn clear(
    platform: &mut dyn Platform,
    window: WindowHandle,
    sends: Sends,
) -> Result<(), Error> {
    let open = match (platform.menu(window)?, sends) {
        (Menu::Closed, _)
        | (Menu::Itself, Sends::Pointer)
        | (Menu::Keys, Sends::Escape | Sends::Drag | Sends::Pointer) => return Ok(()),
        (Menu::Itself, Sends::Keys | Sends::Escape | Sends::Drag) | (Menu::Over, _) => OPEN,
        (Menu::Keys, Sends::Keys) => DRAWN,
    };
    Err(Error::new(ErrorCode::Refused, open))
}

/// What a line sends that a menu would take, and the targets the pointer
/// goes to. None for a line that sends neither keys nor the pointer. Of a
/// `key` line the first key counts: each is held to `clear` as it is sent.
fn sends(command: &Command) -> Option<(Sends, Vec<Target>)> {
    match command {
        Command::Named(named) => sends(named.line()),
        Command::Type { .. } => Some((Sends::Keys, Vec::new())),
        Command::Key { presses } => {
            let plain = presses
                .first()
                .filter(|first| first.combo.modifiers.is_empty());
            let first = plain.map_or(Sends::Keys, |first| Sends::key(first.combo.key));
            Some((first, Vec::new()))
        }
        Command::Hold {
            what: Hold::Key(combo),
        } => Some((Sends::key(combo.key), Vec::new())),
        Command::Click { target, .. }
        | Command::Move { target, .. }
        | Command::Hold {
            what: Hold::Mouse { target, .. },
        } => Some((Sends::Pointer, vec![*target])),
        Command::Drag { from, to } => Some((Sends::Drag, vec![*from, *to])),
        Command::Scroll { target, .. } => Some((Sends::Pointer, target.iter().copied().collect())),
        Command::Hold {
            what: Hold::Keys(_),
        }
        | Command::Release { .. }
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
        (Desktop::Person | Desktop::Own, Mode::Auto | Mode::Drive | Mode::DryRun | Mode::Guide) => {
            true
        }
    };
    let (Some(session), Some((sends, targets)), true) = (frame.window, sends(command), sent) else {
        return Ok(());
    };
    // The window an element is in: one the session's window owns, or it.
    let of = |id: u32| snapshot.and_then(|snapshot| snapshot.owned(id));
    let window = |id: Option<u32>| id.and_then(of).map_or(session, |(owned, _)| owned);
    if matches!(sends, Sends::Keys | Sends::Escape) {
        return clear(platform, window(frame.typing), sends);
    }
    // In drive mode a drag is what a hand does with the pointer.
    let sends = match frame.mode {
        Mode::Background => sends,
        Mode::Auto | Mode::Drive | Mode::DryRun | Mode::Guide => Sends::Pointer,
    };
    targets.iter().try_for_each(|target| {
        let id = match target {
            Target::Element(id) => Some(*id),
            Target::Point { .. } => None,
        };
        clear(platform, window(id), sends)
    })
}

/// `clear`, before one event of a drive line: for its `keys`, or for the
/// pointer on its way to each of `aims`, the windows the line's elements
/// are in (None for the session's own), and to a point when `points`.
pub(super) fn drive(
    platform: &mut dyn Platform,
    session: WindowHandle,
    aims: impl Iterator<Item = Option<WindowHandle>>,
    (points, keys): (bool, Option<Sends>),
) -> Result<(), Error> {
    if let Some(sends) = keys.or(points.then_some(Sends::Pointer)) {
        clear(platform, session, sends)?;
    }
    aims.into_iter()
        .try_for_each(|owned| clear(platform, owned.unwrap_or(session), Sends::Pointer))
}
