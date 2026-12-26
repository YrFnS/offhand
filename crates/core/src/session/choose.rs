//! `set` on a drop-down list that says nothing of its options until it is
//! open, as one of LibreOffice does (`Element::lists_when_open`).
//!
//! Only drive mode does it, with real clicks: one on the list, which opens
//! a window that the session's window owns, and one on the option in that
//! window whose whole name is the text of the line. The gate judged the
//! list and that name before the first, so no option it has not judged is
//! pressed, and each click and key is checked as one of a line of its own.
//!
//! A long list tells only the options in view, so it is gone through page
//! by page from its top, by keys that choose nothing. An option is clicked
//! only once the list stands still: GTK scrolls to a page over a fifth of a
//! second, and a click on its way landed on another option. Where it is not
//! found the list is closed with Esc, which leaves the choice as it was, and
//! the answer names what it showed. Keys go to the list only while it has
//! the keyboard.

use std::time::Duration;

use super::admit::{self, Step};
use super::fresh::Spot;
use super::front::middle;
use super::point::Place;
use crate::actions::{Button, Command, KeyPress, Modifiers};
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Element, Role, Snapshot};
use crate::platform::{ElementAction, Platform, WindowHandle};
use crate::text::quote_shown;

/// How often a list is looked at until it is open, stands still or is
/// closed, and the pause between two looks.
const LOOKS: usize = 10;
const PAUSE: Step<'_> = Step::Wait(Duration::from_millis(100));

/// The most pages of one list that are gone through, and how many in a row
/// that show nothing new are its end: the first key may find it at its top,
/// and the next may only move the cursor to the foot of the page.
const PAGES: usize = 40;
const SAME: usize = 3;

/// The most options an error names, and the most characters of each.
const NAMED: usize = 30;
const NAME_CHARS: usize = 60;

/// Runs one step of drive mode. Keys go out only while the window given
/// with them has the keyboard.
pub(super) type Act<'a> =
    dyn FnMut(&mut dyn Platform, &Step<'_>, Option<WindowHandle>) -> Result<(), Error> + 'a;

/// `needs_drive` for a `set` on such a list in background mode, and what
/// `fill` says of one on a field. `admit` asks this before the gate: nobody
/// approves a line that cannot run.
pub(super) fn offered(
    mode: Mode,
    command: &Command,
    element: Option<&Element>,
    limits: &Limits,
) -> Result<(), Error> {
    let clicks = match mode {
        Mode::Background => false,
        Mode::DryRun | Mode::Guide | Mode::Auto | Mode::Drive => true,
    };
    match (command, element) {
        (Command::Set { value, .. }, Some(field)) if field.capabilities.typed => {
            super::fill::offered(mode, value, field, limits)
        }
        (Command::Set { .. }, Some(list)) if !clicks && list.lists_when_open() => Err(Error::new(
            ErrorCode::NeedsDrive,
            format!(
                "#{} says nothing of its options until a click opens it, so only real input \
                     chooses one",
                list.id
            ),
        )),
        _ => Ok(()),
    }
}

/// What `set` with the text `value` comes to on the element of `spot`.
pub(super) fn step(spot: Spot, value: &str) -> Result<Step<'_>, Error> {
    if spot.element.capabilities.typed || spot.element.lists_when_open() {
        return Ok(Step::SetByHand { on: spot, value });
    }
    let action = ElementAction::SetValue(value.to_owned());
    admit::act(&spot, |can| can.set_value, action, "be set")
}

/// Chooses the option called `name` of the list `on`.
pub(super) fn perform(
    platform: &mut dyn Platform,
    window: WindowHandle,
    (on, name): (&Spot, &str),
    act: &mut Act<'_>,
) -> Result<(), Error> {
    let id = on.element.id;
    let before = platform.owned(window)?;
    act(platform, &click(on), None)?;
    let (list, mut options) = opened(platform, window, (&before, id), act)?;
    let keys = platform.keyboard_in(window)? == list;
    let mut seen: Vec<String> = Vec::new();
    let (mut pages, mut same) = (0, 0);
    let why = loop {
        let mut called = options.iter().filter(|option| option.element.name == name);
        match (called.next(), called.next()) {
            (Some(option), None) if option.element.state.enabled => {
                act(platform, &click(option), None)?;
                return closed(platform, window, (list, id), act);
            }
            (Some(_), None) => break "has that option disabled",
            (Some(_), Some(_)) => break "has several options of exactly this name",
            (None, _) => {}
        }
        let known = seen.len();
        for option in &options {
            if !seen.contains(&option.element.name) {
                seen.push(option.element.name.clone());
            }
        }
        same = if seen.len() == known { same + 1 } else { 0 };
        if !keys || pages == PAGES || same == SAME {
            break "showed no option of exactly this name";
        }
        let key = if pages == 0 { "home" } else { "pagedown" };
        press(platform, list, key, act)?;
        act(platform, &PAUSE, None)?;
        options = still(platform, list, id, act)?;
        pages += 1;
    };
    if keys {
        press(platform, list, "esc", act)?;
    }
    let names = seen.iter().take(NAMED);
    let names: Vec<String> = names.map(|name| quote_shown(name, NAME_CHARS)).collect();
    let more = if seen.len() > NAMED { " and more" } else { "" };
    let left = if keys {
        ""
    } else {
        ". Only what is in view was looked at, and the list is still open; observe again"
    };
    Err(Error::new(
        ErrorCode::Unsupported,
        format!(
            "the list of #{id} {why}, and nothing was chosen; it showed {}{more}{left}",
            names.join(", ")
        ),
    ))
}

/// The window that opened since `before`, with the options it shows.
fn opened(
    platform: &mut dyn Platform,
    window: WindowHandle,
    (before, id): (&[WindowHandle], u32),
    act: &mut Act<'_>,
) -> Result<(WindowHandle, Vec<Spot>), Error> {
    for look in 0..LOOKS {
        if look > 0 {
            act(platform, &PAUSE, None)?;
        }
        let owned = platform.owned(window)?;
        let new = owned.into_iter().find(|owned| !before.contains(owned));
        if let Some(list) = new
            && !shown(platform, list, id)?.is_empty()
        {
            return Ok((list, still(platform, list, id, act)?));
        }
    }
    Err(Error::new(
        ErrorCode::Unsupported,
        format!(
            "a click on #{id} opened no list whose options can be read, and nothing was chosen; \
             what it opened may still be open. Observe again: a field inside it may list `set`"
        ),
    ))
}

/// The options of `list` once two looks in a row find the same ones at the
/// same places.
fn still(
    platform: &mut dyn Platform,
    list: WindowHandle,
    id: u32,
    act: &mut Act<'_>,
) -> Result<Vec<Spot>, Error> {
    let mut last = shown(platform, list, id)?;
    for _ in 0..LOOKS {
        act(platform, &PAUSE, None)?;
        let now = shown(platform, list, id)?;
        let elements = |options: &[Spot]| -> Vec<Element> {
            options
                .iter()
                .map(|option| option.element.clone())
                .collect()
        };
        if elements(&now) == elements(&last) {
            return Ok(now);
        }
        last = now;
    }
    Err(Error::new(
        ErrorCode::Io,
        format!(
            "the list of #{id} does not stand still, and nothing was chosen; it is still open, \
             observe again"
        ),
    ))
}

/// The options of `list` that a click reaches now: what can be selected
/// there. A dialog that opened instead has none, whatever is in it. Each
/// has the number of the closed list, which is the one the caller knows.
fn shown(platform: &mut dyn Platform, list: WindowHandle, id: u32) -> Result<Vec<Spot>, Error> {
    let snapshot = match platform.snapshot(list) {
        Ok(dialog) if dialog.role == Role::Dialog => return Ok(Vec::new()),
        Ok(tree) => Snapshot::from_tree(tree),
        Err(gone) if gone.code == ErrorCode::StaleRef => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let bounds = platform.window(list, None)?.bounds;
    let option = |element: &Element| {
        let handle = snapshot.handle(element.id)?;
        let element = Element {
            id,
            ..element.clone()
        };
        let spot = Spot {
            element,
            handle,
            window: Some(list),
            risky_there: false,
            texts: Vec::new(),
        };
        let at = middle(&spot).ok()?;
        let listed = spot.element.capabilities.select && !spot.element.name.is_empty();
        (listed && bounds.holds(at.x, at.y)).then_some(spot)
    };
    Ok(snapshot.elements().iter().filter_map(option).collect())
}

/// Waits until the list is closed, so that the next line finds the window
/// with the option chosen.
fn closed(
    platform: &mut dyn Platform,
    window: WindowHandle,
    (list, id): (WindowHandle, u32),
    act: &mut Act<'_>,
) -> Result<(), Error> {
    for _ in 0..LOOKS {
        if !platform.owned(window)?.contains(&list) {
            return Ok(());
        }
        act(platform, &PAUSE, None)?;
    }
    Err(Error::new(
        ErrorCode::Io,
        format!(
            "the list of #{id} is still open after a click on the option, which may or may not \
             be chosen; observe again"
        ),
    ))
}

fn click(on: &Spot) -> Step<'static> {
    Step::Click {
        on: Place::Element(on.clone()),
        button: Button::Left,
        double: false,
        modifiers: Modifiers::default(),
    }
}

fn press(
    platform: &mut dyn Platform,
    list: WindowHandle,
    key: &str,
    act: &mut Act<'_>,
) -> Result<(), Error> {
    let presses = [KeyPress::parse(key)?];
    let step = Step::Key {
        presses: &presses,
        on: None,
        judged: None,
    };
    act(platform, &step, Some(list))
}
