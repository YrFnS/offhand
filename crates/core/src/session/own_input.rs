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
//!    the window that is the element itself. An element drawn by its
//!    parent has none: where a platform can show that a key posted to the
//!    session's window reaches the element, as for a web page, it asks
//!    the element to take the keyboard of its page before every post, and
//!    answers `refused` with nothing posted when the element does not
//!    then read as the one that has it; anywhere else it answers
//!    `unsupported`. `type`, and a `key`
//!    that makes a character (a letter, a digit, punctuation), go only to
//!    a text field that can be written: by its role and by the `set` it
//!    offers, both. Any other target is `refused` before anybody is asked
//!    (see `takes`). A key with a name goes to any target.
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
//! 5. What stays refused, with nothing posted: `move`, `drag`, a click
//!    that is not a plain left one, a `scroll` that names a point or
//!    nothing, and a key with a modifier, which a posted key cannot hold
//!    down. All are `needs_drive`, before anything is read and before the
//!    gate (`performs`): the person is not asked about a line that cannot
//!    run, however risky the name of what it names.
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
//!    with a look at the stop key between two calls, and no pause: the
//!    platform reads the target again for each call, which a busy app
//!    answers late, and no run showed that more is needed. A line that
//!    fails part way says how many characters were posted. The Windows
//!    crate's `post` says what a run showed.

use std::iter;

use super::admit;
use super::background::{needs_drive, plain_click};
use super::drive;
use super::fresh;
use super::own_desktop::no_window;
use super::point::{Frame, Place};
use super::stop_key::StopKey;
use crate::actions::{Command, Key, KeyPress, Target};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::perception::{Element, Role, Snapshot};
use crate::platform::{ElementHandle, Platform, Posted, WindowHandle};

/// How many characters of a `type` line go to the platform in one call.
// shortcut: a constant; make it a setting when an app needs another size.
const CHUNK: usize = 100;

/// Why a click that is not a plain left one is not posted.
const NOT_PLAIN: &str = "only a plain left click is posted to a window: no other button, no \
                         double click and no modifier key";

/// The element a `type` or `key` line acts on, which the safety gate
/// judges: the one that holds keyboard focus, or on the agent's own desktop
/// the typing target, read again and with the handle its keys are posted
/// to. None for any other line.
///
/// There, a line with no target is `refused`, and so is one that sends a
/// character to a target that is no text field (`takes`): nobody is asked
/// about a line that cannot run.
pub(super) fn keys_to(
    platform: &mut dyn Platform,
    frame: Frame,
    snapshot: Option<&Snapshot>,
    command: &Command,
) -> Result<Option<(Element, Option<ElementHandle>)>, Error> {
    let (presses, verb): (&[KeyPress], _) = match command {
        Command::Type { .. } => (&[], "`type`"),
        Command::Key { presses } => (presses, "`key`"),
        Command::Click { .. }
        | Command::Move { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Set { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Wait { .. }
        | Command::Confirm { .. } => return Ok(None),
    };
    match frame.desktop {
        Desktop::Person => Ok(Some((admit::focused(platform, frame, verb)?, None))),
        Desktop::Own => {
            frame.window.ok_or_else(no_window)?;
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
            let character = |press: &&KeyPress| matches!(press.combo.key, Key::Char(_));
            match presses.iter().find(character) {
                Some(press) => takes(&target.element, &format!("the key `{}`", press.combo))?,
                None if matches!(command, Command::Type { .. }) => takes(&target.element, verb)?,
                None => {}
            }
            Ok(Some((target.element, Some(target.handle))))
        }
    }
}

/// `refused` unless `target` takes text: it is a text field or a combo box
/// (its role) that can be written (it offers `set`), as the search box of a
/// page often is. `what` is the `type` line, or the key of a `key` line
/// that makes a character.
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
            | Role::Menu
            | Role::MenuItem
            | Role::Tab
            | Role::TreeItem
            | Role::Slider
            | Role::Window
            | Role::Dialog
            | Role::Group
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
/// cannot perform whatever is on screen: `move` and `drag`, a click that is
/// not a plain left one, a `scroll` at a point or at nothing, and a key
/// with a modifier. `admit` asks this first, before anything is read and
/// before the safety gate, so the person is never asked about such a line.
pub(super) fn performs(desktop: Desktop, command: &Command) -> Result<(), Error> {
    let Desktop::Own = desktop else {
        return Ok(());
    };
    let why = match command {
        Command::Move { .. } => "`move` moves the pointer",
        Command::Drag { .. } => "`drag` moves the pointer",
        Command::Click {
            button,
            double,
            modifiers,
            ..
        } if !plain_click(*button, *double, *modifiers) => NOT_PLAIN,
        Command::Scroll {
            target: Some(Target::Point { .. }),
            ..
        } => "only the pointer reaches a point",
        Command::Scroll { target: None, .. } => "a scroll with no element",
        Command::Key { presses } => return plain(presses),
        Command::Click { .. }
        | Command::Scroll { .. }
        | Command::Type { .. }
        | Command::Set { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Wait { .. }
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

/// `refused` while the person is not shown the agent's own desktop: posted
/// input runs there only while the watch window is there to be seen, and
/// no setting lets it run unseen. Asked of the platform each time, at the
/// moment before a post: a window that was there a moment ago is no answer.
fn shown(platform: &mut dyn Platform) -> Result<(), Error> {
    if platform.shown_to_person() {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        "on the agent's own desktop `type`, `key` and a posted click run only while the watch \
         window shows that desktop to the person, and it is not there now. The setting \
         `watch.show` turns it on, and it stays off for a run started with `--no-watch`",
    ))
}

/// `refused` for a line that would be posted on `desktop`, the agent's own,
/// while the person is not shown it: `type`, `key`, a click at a point, and
/// a click on `element` when it offers no press action. `admit` asks this
/// before the safety gate, so the person is not asked about a line that
/// cannot run. Nothing is asked of the platform for any other line, or on
/// the person's desktop.
pub(super) fn seen_by_person(
    platform: &mut dyn Platform,
    desktop: Desktop,
    command: &Command,
    element: Option<&Element>,
) -> Result<(), Error> {
    let posted = match (desktop, command) {
        (Desktop::Person, _) => false,
        (Desktop::Own, Command::Type { .. } | Command::Key { .. }) => true,
        (Desktop::Own, Command::Click { target, .. }) => match target {
            Target::Point { .. } => true,
            Target::Element(_) => element.is_some_and(|element| !element.capabilities.press),
        },
        (
            Desktop::Own,
            Command::Move { .. }
            | Command::Drag { .. }
            | Command::Scroll { .. }
            | Command::Set { .. }
            | Command::Focus { .. }
            | Command::State { .. }
            | Command::Window { .. }
            | Command::Open { .. }
            | Command::Wait { .. }
            | Command::Confirm { .. },
        ) => false,
    };
    if posted { shown(platform) } else { Ok(()) }
}

/// `error`, for a line that stopped part way, with how much of it was
/// posted before: `sent` of its `all` `things`.
fn after(sent: usize, all: usize, things: &str, error: Error) -> Error {
    if sent == 0 {
        return error;
    }
    let message = &error.message;
    let told = format!("the first {sent} of the {all} {things} were posted, and then: {message}");
    Error::new(error.code, told)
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
        return Err(needs_drive(Desktop::Own, NOT_PLAIN));
    }
    let (x, y) = match on {
        Place::Point(at) => (at.x, at.y),
        Place::Element(spot) => {
            let aim = drive::middle(spot)?;
            (aim.x, aim.y)
        }
    };
    let window = window.ok_or_else(no_window)?;
    shown(platform)?;
    platform.post(window, &Posted::Click { x, y })
}

/// Posts `text` to the typing target `to`, `CHUNK` characters to a call,
/// with a look at the stop key before each call after the first: a stop
/// ends the line there, and what was posted stays posted. So does a watch
/// window that is gone before a call (`shown`). A line break written as
/// two characters is one, as in drive mode.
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
        let posted =
            shown(platform).and_then(|()| platform.post(window, &Posted::Text { to, text }));
        posted.map_err(|error| after(index * CHUNK, characters.len(), "characters", error))?;
    }
    Ok(())
}

/// Posts each of `presses` to the typing target `to`, as often as it
/// repeats, with a look at the stop key before each key after the first,
/// as between the parts of a text, and at the watch window before every
/// key. Nothing is posted when one of them holds a modifier.
pub(super) fn keys(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    to: ElementHandle,
    presses: &[KeyPress],
    stop_key: &mut StopKey,
) -> Result<(), Error> {
    plain(presses)?;
    let window = window.ok_or_else(no_window)?;
    let all = presses.iter().map(|press| usize::from(press.repeat)).sum();
    let keys = presses
        .iter()
        .flat_map(|press| iter::repeat_n(press.combo.key, usize::from(press.repeat)));
    for (index, key) in keys.enumerate() {
        if index > 0 {
            stop_key.check(platform)?;
        }
        let posted = shown(platform).and_then(|()| platform.post(window, &Posted::Key { to, key }));
        posted.map_err(|error| after(index, all, "keys", error))?;
    }
    Ok(())
}
