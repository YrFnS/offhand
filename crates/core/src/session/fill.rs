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
//! moved nothing. So the field has to show each character before the next
//! is typed, and the line ends where it does not (`may_have_read`). The key
//! that selects shows nothing in the text, so only the first character
//! tells that the app reads its keys.
//!
//! At the end the field must read as the text. One that is a secret is
//! never read: each of its keys gets a fixed time, less than half a second,
//! and the line is done once they are typed. A page that is busy for
//! longer, and then gives the keyboard to another field, gets the rest of
//! the secret there, where it may stand in plain sight.

use std::time::Duration;

use super::admit::Step;
use super::choose::Act;
use super::fresh::Spot;
use super::{front, limits};
use crate::actions::Command;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Element;
use crate::platform::{ElementAction, Platform, WindowHandle};
use crate::safety;

/// How often the field is looked at until it shows a key, and the pause
/// between two looks. The key that selects, and each of a secret, costs all
/// of them.
// shortcut: each character costs a few reads of the window, so a text of
// thousands takes minutes; read less often once a field is known to need it.
const LOOKS: usize = 15;
const PAUSE: Step<'_> = Step::Wait(Duration::from_millis(20));

/// Whether `set` with `text` can run on such a field.
pub(super) fn offered(
    mode: Mode,
    text: &str,
    field: &Element,
    limits: &Limits,
) -> Result<(), Error> {
    let id = field.id;
    match mode {
        Mode::Background => {
            return Err(Error::new(
                ErrorCode::NeedsDrive,
                format!("#{id} takes text from the keyboard only, so only real input sets it"),
            ));
        }
        Mode::DryRun | Mode::Guide | Mode::Auto | Mode::Drive => {}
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
    let text = text.to_owned();
    limits::check(&Command::Type { text }, limits)
        .map_err(|error| error.context(format!("#{id} takes text from the keyboard only")))
}

/// Replaces the text of the field `on` with `text`.
pub(super) fn perform(
    platform: &mut dyn Platform,
    window: WindowHandle,
    (on, text): (&Spot, &str),
    act: &mut Act<'_>,
) -> Result<(), Error> {
    front::check(platform, window, (&[], 0))?;
    let focus = Step::Act {
        handle: on.handle,
        action: ElementAction::Focus,
    };
    act(platform, &focus, None)?;
    let keyboard = platform.keyboard_in(window)?;
    // Sends one key, and gives what the field held before it and after.
    let mut send = |platform: &mut dyn Platform, step: &Step<'_>| {
        let before = has_keyboard(platform, window, on)?;
        act(platform, step, Some(keyboard))?;
        let now = look(platform, on, act, |now| now != before.as_deref())?;
        Ok::<_, Error>((before, now))
    };
    let mut old = None;
    for press in safety::clears(text) {
        let presses = &[press];
        let (on, judged) = (None, None);
        (_, old) = send(
            platform,
            &Step::Key {
                presses,
                on,
                judged,
            },
        )?;
    }
    // It held the text already, and may show nothing of a key typed over it.
    if old.as_deref() == Some(text) {
        return Ok(());
    }
    let mut so_far = String::new();
    for typed in text.chars() {
        so_far.push(typed);
        let key = &typed.to_string();
        let (before, now) = send(
            platform,
            &Step::Type {
                text: key,
                on: None,
                judged: None,
            },
        )?;
        // The page put in what was left, so a key more would show nothing.
        if now.as_deref() == Some(text) {
            break;
        }
        let unread = |now: &str| !may_have_read(now, old.as_deref(), &so_far);
        if now == before && now.as_deref().is_some_and(unread) {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "#{} did not show the last key in time, so nothing more was typed: the page \
                     is busy, or cuts or leaves out what is typed there. It may hold a part of \
                     the text, now or in a moment; observe again",
                    on.element.id
                ),
            ));
        }
    }
    let secret = safety::secret_field(&on.element).is_some();
    let done = |now: Option<&str>| now.map_or(secret, |now| now == text);
    if done(look(platform, on, act, done)?.as_deref()) {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Unsupported,
        format!(
            "the text was typed, and #{} does not read as that text: the page may have changed \
             it, or kept what was there; observe again",
            on.element.id
        ),
    ))
}

/// Whether a field that a key changed nothing of may have read it: it holds
/// what was typed `so_far`, or more that the page put there itself, as the
/// next `/` of a date. The `old` text may begin with the same characters,
/// and tells nothing. In these cases nothing tells a busy page from one that
/// goes on, so it gets the next key: the first that differs ends the line.
fn may_have_read(now: &str, old: Option<&str>, so_far: &str) -> bool {
    now == so_far || (now.starts_with(so_far) && old != Some(now))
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
/// that is a secret, and for no other.
fn read(platform: &mut dyn Platform, on: &Spot) -> Result<(Option<u64>, Option<String>), Error> {
    let now = platform.element(on.handle)?;
    let told = now.identity;
    let now = Element::read(on.element.id, on.element.depth, now);
    if now.value.is_none() && safety::secret_field(&now).is_none() {
        return Err(Error::new(
            ErrorCode::Unsupported,
            format!(
                "#{} does not say what it holds, so nothing tells whether it takes what is typed",
                now.id
            ),
        ));
    }
    Ok((told, now.value))
}
