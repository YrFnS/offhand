//! Posted input: what background mode does on the agent's own desktop for
//! a click no accessibility action performs, the wheel at a point, `drag`,
//! `type` and a plain `key`.
//!
//! That desktop has no pointer and no keyboard: real input reaches the
//! person's desktop only. So these lines go to one window as messages
//! (`Platform::post`), and the rules are:
//!
//! 1. Where typed text goes. Nothing holds keyboard focus there, so `type` and
//!    `key` go to the typing target: the element the last `focus #N` line
//!    named. On that desktop `focus` asks nothing of the platform and only
//!    notes the element, which must say it can take focus. The target is an
//!    element of one snapshot, as every ref is: the next `observe` forgets it,
//!    and so does `settle` in a window that changed. A batch that types after
//!    either names it again. With no target the line is `refused` and says so.
//!    A platform posts keys to the window that is the element itself. An
//!    element drawn by its parent has none: where a platform can show that a
//!    key posted to the session's window reaches the element, as for a web page
//!    and a text field of a WPF app, it asks the element to take the keyboard of
//!    its page or window before every post, and answers `refused` with nothing
//!    posted when the element does not then read as the one that has it;
//!    anywhere else it answers `unsupported`.
//!    A page gets keys only when its address is one `open` goes to unasked
//!    (`own_post::page`): a browser shows its settings, its developer tools and
//!    a file as documents too. `type`, and a `key` that makes a character (one
//!    with no `ctrl`), go only to a text field or a combo box that can be
//!    written: by its role and by the `set` it offers, both. Any other target
//!    is `refused` before anybody is asked (see `takes`). A key with a name
//!    goes to any target.
//! 2. What the gate judges. The typing target stands where the focused element
//!    stands on the person's desktop: it is read again when the line runs, and
//!    the same gate judges it, so a password field waits for a yes, as does
//!    Enter, a space or a line break on a control named with a risk word, and a
//!    risk shortcut. A click is judged on the element it names or the one at
//!    its point, as in drive mode. `admit` does all of it before a `Step`
//!    exists, so nothing is posted first. What a `type` line holds after a tab
//!    or a line break is judged again before it is posted, as in drive mode
//!    (`rejudge`): the target is read once more, and it is the element the
//!    platform then asks to take the keyboard.
//! 3. The mouse. A plain `click #N` presses through the accessibility action when
//!    the element has one. When it has none, and for `right`, `middle` and
//!    `double`, the click is posted at the element's middle; `click X,Y` is posted
//!    at the pixel, which `point` has held to the window and its picture as in
//!    every mode, and so is the wheel of a `scroll` that names a point. A press
//!    can change what is under it, so the second click of a `double` one is judged
//!    again (`own_mouse`), as is the end of a `drag` before the button goes up
//!    there. `drag` is posted in steps, each behind the checks a click has, and
//!    lets go of the button however it ends (`own_drag`). Both its ends are in one
//!    window: the window a button went down in has the mouse until the button goes
//!    up, so an app gives nothing to another window from posted messages.
//! 4. Reading back. A posted message is queued, not answered: a line is
//!    done when the platform has queued it, and an app may still ignore
//!    it. What it did shows in the batch's look at the window (`change`),
//!    and in the next `observe`, which is what a caller checks a typed
//!    text against before it presses anything that uses the text.
//! 5. What stays refused, with nothing posted: `move`, a `scroll` that
//!    names nothing, a `drag` from one window to another, and a click or a
//!    key with the Windows key. So do an access key and what uses the
//!    clipboard (`holds`). All are `needs_drive`, before anything is read and
//!    before the gate (`performs`): the person is not asked about a line that
//!    cannot run, however risky the name of what it names. Any other click or
//!    key may hold modifiers (`Posted::Held`), and the gate judges it as it
//!    does in drive mode.
//! 6. Never on the person's desktop. Only a session whose desktop is
//!    `Desktop::Own` gets here, and that is a background session.
//! 7. Only while the person is shown that desktop. The platform is asked
//!    (`Platform::shown_to_person`) before the gate, so nobody is asked
//!    about a line that cannot run, and again before every post: the first
//!    of a line, each part of a text and each key. A no is `refused`, and a
//!    line it stops part way says how much was posted. A setting can turn
//!    the watch window off, and posted input goes with it; none lets posted
//!    input run unseen. An accessibility action is not posted input.
//! 8. Speed. A text goes to the platform `CHUNK` characters to a call,
//!    and a call ends after a tab or a line break (`own_post`),
//!    with a look at the stop key between two calls, and no pause: the
//!    platform reads the target again for each call, which a busy app
//!    answers late, and no run showed that more is needed. A line that
//!    fails part way says how many characters were posted. The Windows
//!    crate's `post` says what a run showed.
//! 9. Not behind an open menu, which would take the keys and the click in
//!    the place of the element the gate judged (`menu`): asked before the
//!    gate and again before every post, as the watch window is.

use super::background::{HOLDS, needs_drive, plain_click};
use super::fresh;
use super::own_desktop::no_window;
use super::own_post;
use super::point::Frame;
use crate::actions::{Command, Hold, Key, KeyPress, NamedKey, Target};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::perception::{Element, Role, Snapshot};
use crate::platform::{ElementHandle, Platform};
use crate::safety::RiskRules;

/// What `move` is refused with. A posted move reached a control, and no
/// tooltip came: Windows shows one where the pointer is, and the person's
/// pointer is on their desktop.
const NO_TOOLTIP: &str = "`move` moves the pointer, and that desktop has none, so no tooltip \
     shows there. What one would say is read as the whole text of the element, where its app \
     gives it out: `observe` with `within` its number and `from` 0";

/// The element a `type` or `key` line acts on, which the safety gate
/// judges: the one that holds keyboard focus, or on the agent's own desktop
/// the typing target, read again and with the handle its keys are posted
/// to. None for any other line.
///
/// There, a line with no target is `refused`, and so is one that sends a
/// character to a target that takes none (`takes`), and one for an element
/// of a page that gets no keys by `rules` is `unsupported`
/// (`own_post::page`): nobody is asked about a line that cannot run.
pub(super) fn keys_to(
    platform: &mut dyn Platform,
    frame: Frame,
    snapshot: Option<&Snapshot>,
    command: &Command,
    rules: &RiskRules,
) -> Result<Option<(Element, Option<ElementHandle>)>, Error> {
    let (presses, verb): (&[KeyPress], _) = match command {
        Command::Type { .. } => (&[], "`type`"),
        Command::Key { presses } => (presses, "`key`"),
        Command::Hold { what: Hold::Key(_) } => (&[], "`hold`"),
        Command::Click { .. }
        | Command::Move { .. }
        | Command::Hold { .. }
        | Command::Release { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Set { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Close { .. }
        | Command::Clipboard { .. }
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Named(_)
        | Command::Confirm { .. } => return Ok(None),
    };
    match frame.desktop {
        Desktop::Person => Ok(Some((fresh::focused_in(platform, frame, verb)?, None))),
        Desktop::Own => {
            let window = frame.window.ok_or_else(no_window)?;
            let id = frame.typing.ok_or_else(|| {
                Error::new(
                    ErrorCode::Refused,
                    format!(
                        "on the agent's own desktop nothing holds the keyboard, so {verb} goes \
                         to the element a `focus` line named, and none has named one since the \
                         window was read last; put `focus \"name\"` or `focus #N` before this \
                         line, with the name or the number of the field"
                    ),
                )
            })?;
            let target = fresh::named(platform, snapshot, id)?;
            // With Ctrl it is a shortcut, which the whole window hears.
            let character = |press: &&KeyPress| {
                matches!(press.combo.key, Key::Char(_)) && !press.combo.modifiers.ctrl
            };
            match presses.iter().find(character) {
                Some(press) => takes(&target.element, &format!("the key `{}`", press.combo))?,
                None if matches!(command, Command::Type { .. }) => takes(&target.element, verb)?,
                None => {}
            }
            let window = match target.window {
                Some(owned) => own_post::no_page(platform, owned, target.handle)?,
                None => window,
            };
            own_post::page(platform, window, target.handle, rules)?;
            Ok(Some((target.element, Some(target.handle))))
        }
    }
}

/// `refused` unless `target` takes text: it is a text field or a combo box
/// (its role) that can be written (it offers `set`), as the search box of a
/// page often is. `what` is the `type` line, or the key of a `key` line
/// that makes a character. A list of a page that only opens (`<select>`)
/// is such a combo box in Chromium: a letter chose the option that starts
/// with it.
///
/// A window gives a character that its target does not take to its other
/// controls, as the access key of one of them: a letter posted to a button
/// pressed it, and so can press a control named with a risk word that the
/// gate never saw. A key with a name (Enter, Tab, an arrow) is no
/// character, and goes to any target.
fn takes(target: &Element, what: &str) -> Result<(), Error> {
    let lacks = match (target.role, target.capabilities.set_value) {
        (Role::TextField | Role::ComboBox, true) => return Ok(()),
        (Role::TextField | Role::ComboBox, false) => " that cannot be written",
        (
            Role::Button
            | Role::Link
            | Role::CheckBox
            | Role::RadioButton
            | Role::List
            | Role::ListItem
            | Role::Table
            | Role::Menu
            | Role::MenuItem
            | Role::Tab
            | Role::TreeItem
            | Role::Slider
            | Role::Window
            | Role::Dialog
            | Role::Group
            | Role::Heading
            | Role::Text
            | Role::Image
            | Role::Document
            | Role::Other,
            true | false,
        ) => "",
    };
    Err(Error::new(
        ErrorCode::Refused,
        format!(
            "on the agent's own desktop {what} goes only to a text field or a combo box that \
             can be written, and #{} is a {}{lacks}: a character sent to another control can \
             press a control of its window. Name the field with `focus #N` first. Nothing was \
             posted and nobody was asked",
            target.id,
            target.role.word()
        ),
    ))
}

/// `needs_drive` for a line that a session on `desktop`, the agent's own,
/// cannot perform whatever is on screen: `move`, a `scroll` at nothing, a
/// `drag` whose ends `snapshot` lists in two windows, a click with the
/// Windows key, and the keys that `holds` names. `admit` asks this first,
/// before anything is read and before the safety gate, so the person is never
/// asked about such a line.
pub(super) fn performs(
    desktop: Desktop,
    snapshot: Option<&Snapshot>,
    command: &Command,
) -> Result<(), Error> {
    let Desktop::Own = desktop else {
        return Ok(());
    };
    // The window a place is in, when that is one the session's owns.
    let window = |target: &Target| match target {
        Target::Element(id) => snapshot.and_then(|snapshot| Some(snapshot.owned(*id)?.0)),
        Target::Point { .. } => None,
    };
    let why = match command {
        Command::Named(named) => return performs(desktop, snapshot, named.line()),
        Command::Move { .. } => NO_TOOLTIP,
        Command::Hold { .. } | Command::Release { .. } => HOLDS,
        Command::Drag { from, to } if window(from) != window(to) => {
            "a drag from one window to another"
        }
        Command::Click { modifiers, .. } if modifiers.meta => "a click with the Windows key held",
        Command::Scroll { target: None, .. } => {
            "a scroll that names no element; name the one to scroll, as in `scroll #20 down`"
        }
        Command::Key { presses } => return holds(presses),
        Command::Click { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Type { .. }
        | Command::Set { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Close { .. }
        | Command::Clipboard { .. }
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => return Ok(()),
    };
    Err(needs_drive(Desktop::Own, why))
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

/// `needs_drive` when one of `presses` is a combination that no key posted
/// to one window makes, or that is not to be made there unseen:
/// - one with the Windows key, which the system takes and no app;
/// - an access key (`alt` and a character), which presses whatever control
///   of the window has that letter, while the gate judges the target alone;
/// - one that copies, cuts or pastes: that desktop has the person's
///   clipboard, and background mode leaves it alone.
pub(super) fn holds(presses: &[KeyPress]) -> Result<(), Error> {
    let why = |press: &KeyPress| {
        let (held, key) = (press.combo.modifiers, press.combo.key);
        let clipboard = match key {
            Key::Char(key) => held.ctrl && matches!(key.to_ascii_lowercase(), 'c' | 'x' | 'v'),
            Key::Named(NamedKey::Insert) => held.ctrl || held.shift,
            Key::Named(NamedKey::Delete) => held.shift,
            Key::Named(_) => false,
        };
        if held.meta {
            Some("holds the Windows key, which the system takes, on the person's desktop")
        } else if held.alt && matches!(key, Key::Char(_)) {
            Some(
                "is an access key, and nothing shows which control it would press: name that \
                 one in a `click` line",
            )
        } else if clipboard {
            Some(
                "uses the clipboard, which that desktop shares with the person's: `type` or \
                 `set` writes a text, and `observe` reads one",
            )
        } else {
            None
        }
    };
    let found = presses
        .iter()
        .find_map(|press| Some((press.combo, why(press)?)));
    found.map_or(Ok(()), |(combo, why)| {
        Err(needs_drive(Desktop::Own, &format!("`{combo}` {why}")))
    })
}

/// True for a line that background mode posts on `desktop`, the agent's
/// own: `type`, `key`, `drag`, a click or a scroll at a point, and a click
/// on `element` when it is not a plain one or the element offers no press
/// action. False for any other line, and on the person's desktop, where
/// background mode posts nothing.
pub(super) fn posted(desktop: Desktop, command: &Command, element: Option<&Element>) -> bool {
    match (desktop, command) {
        (Desktop::Person, _) => false,
        (Desktop::Own, Command::Named(named)) => posted(desktop, named.line(), element),
        (
            Desktop::Own,
            Command::Type { .. }
            | Command::Key { .. }
            | Command::Drag { .. }
            | Command::Scroll {
                target: Some(Target::Point { .. }),
                ..
            }
            | Command::Click {
                target: Target::Point { .. },
                ..
            },
        ) => true,
        (
            Desktop::Own,
            Command::Click {
                target: Target::Element(_),
                button,
                double,
                modifiers,
            },
        ) => {
            let presses = element.is_none_or(|element| element.capabilities.press);
            !presses || !plain_click(*button, *double, *modifiers)
        }
        (
            Desktop::Own,
            Command::Move { .. }
            | Command::Hold { .. }
            | Command::Release { .. }
            | Command::Scroll { .. }
            | Command::Set { .. }
            | Command::Focus { .. }
            | Command::State { .. }
            | Command::Window { .. }
            | Command::Open { .. }
            | Command::Close { .. }
            | Command::Clipboard { .. }
            | Command::Wait { .. }
            | Command::WaitFor { .. }
            | Command::Confirm { .. },
        ) => false,
    }
}

/// `refused` for a line that would be posted (`posted`) while the person
/// is not shown the agent's own desktop. `admit` asks this before the
/// safety gate, so the person is not asked about a line that cannot run.
/// Nothing is asked of the platform for any other line.
pub(super) fn seen_by_person(
    platform: &mut dyn Platform,
    desktop: Desktop,
    command: &Command,
    element: Option<&Element>,
) -> Result<(), Error> {
    if posted(desktop, command, element) {
        own_post::shown(platform)
    } else {
        Ok(())
    }
}
