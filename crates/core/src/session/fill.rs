//! `set` on a field that no accessibility action writes, as those of a page
//! in Chromium on Linux (`Capabilities::typed`): drive mode gives it the
//! keyboard, selects its text and types the new one, as a person would.
//!
//! The gate judged the line as `set` and as the typing it is, before the
//! field is touched. A line break or a tab would press a button or leave
//! the field, so a text with one is refused before anybody is asked.
//!
//! What is typed goes to whatever has the keyboard, and a page may hand
//! that on at any key. So before each key the window is asked who has it,
//! and only the field the gate judged gets the key. The field's own word is
//! not asked for: Chromium's give it while the address bar has the keyboard.
//! An app reads its keys in its own time, and one it has not read yet has
//! moved nothing, so the next key waits until the field shows the last.
//!
//! At the end the field must read as the text. One that is a secret is
//! never read, and that line is done once its keys are typed.

use std::time::Duration;

use super::admit::Step;
use super::choose::Act;
use super::fresh::Spot;
use super::front;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Element;
use crate::platform::{ElementAction, Platform, WindowHandle};
use crate::safety;

/// How often the field is looked at until it shows a key, and the pause
/// between two looks. A key it shows nothing of, as those of a password,
/// costs all of them.
// shortcut: each character costs a few reads of the window, so a text of
// thousands takes minutes; read less often once a field is known to need it.
const LOOKS: usize = 15;
const PAUSE: Step<'_> = Step::Wait(Duration::from_millis(20));

/// Whether `set` with `text` can run on such a field.
pub(super) fn offered(mode: Mode, text: &str, field: &Element) -> Result<(), Error> {
    let id = field.id;
    if mode == Mode::Background {
        return Err(Error::new(
            ErrorCode::NeedsDrive,
            format!("#{id} takes text from the keyboard only, so only drive mode sets it"),
        ));
    }
    if text.contains(safety::moves_keyboard) {
        return Err(Error::new(
            ErrorCode::Unsupported,
            format!(
                "#{id} takes text from the keyboard only, where a line break or a tab may press \
                 a button or leave the field: `focus #{id}`, then `type` the text"
            ),
        ));
    }
    Ok(())
}

/// Replaces the text of the field `on` with `text`.
pub(super) fn perform(
    platform: &mut dyn Platform,
    window: WindowHandle,
    (on, text): (&Spot, &str),
    act: &mut Act<'_>,
) -> Result<(), Error> {
    front::check(platform, window, &[])?;
    let focus = Step::Act {
        handle: on.handle,
        action: ElementAction::Focus,
    };
    act(platform, &focus, None)?;
    let keyboard = platform.keyboard_in(window)?;
    let mut send = |platform: &mut dyn Platform, step: &Step<'_>| {
        let before = has_keyboard(platform, window, on)?;
        act(platform, step, Some(keyboard))?;
        look(platform, on, act, |now| now != before.as_deref()).map(drop)
    };
    for press in safety::clears(text) {
        let presses = &[press];
        send(platform, &Step::Key { presses, on: None })?;
    }
    for typed in text.chars() {
        let text = &typed.to_string();
        send(platform, &Step::Type { text, on: None })?;
    }
    let done = |now: Option<&str>| now.is_none_or(|now| now == text);
    if done(look(platform, on, act, done)?.as_deref()) {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Unsupported,
        format!(
            "the text was typed, and #{} does not read as that text: the page may have cut or \
             changed it, or kept what was there; observe again",
            on.element.id
        ),
    ))
}

/// What the field `on` holds, or `stale_ref` unless it is the element of
/// `window` that has the keyboard now, and still what the gate judged.
fn has_keyboard(
    platform: &mut dyn Platform,
    window: WindowHandle,
    on: &Spot,
) -> Result<Option<String>, Error> {
    let (told, value) = read(platform, on)?;
    let has = platform.focused(window)?.is_some_and(|has| {
        let same = told.is_some() && has.identity == told;
        let has = Element::read(on.element.id, on.element.depth, has);
        let facts = |one: &Element| (one.role, one.name.clone(), one.state.password);
        same && facts(&has) == facts(&on.element)
    });
    if has {
        return Ok(value);
    }
    Err(Error::new(
        ErrorCode::StaleRef,
        format!(
            "#{} does not have the keyboard, or is no longer what it was, so nothing more was \
             typed and it may hold a part of the text; observe again",
            on.element.id
        ),
    ))
}

/// Looks at the field until what it holds is as `wanted`, `LOOKS` times at
/// most, and gives what it holds then.
fn look(
    platform: &mut dyn Platform,
    on: &Spot,
    act: &mut Act<'_>,
    wanted: impl Fn(Option<&str>) -> bool,
) -> Result<Option<String>, Error> {
    let mut looks = 1;
    loop {
        let (_, now) = read(platform, on).map_err(|error| {
            error.context("keys were sent, and the field may hold the text or a part of it")
        })?;
        if wanted(now.as_deref()) || looks == LOOKS {
            return Ok(now);
        }
        act(platform, &PAUSE, None)?;
        looks += 1;
    }
}

/// The identity of the field and what it holds now, which is None for one
/// that is a secret.
fn read(platform: &mut dyn Platform, on: &Spot) -> Result<(Option<u64>, Option<String>), Error> {
    let now = platform.element(on.handle)?;
    let told = now.identity;
    let now = Element::read(on.element.id, on.element.depth, now);
    Ok((told, now.value))
}
