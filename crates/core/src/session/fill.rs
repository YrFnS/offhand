//! `set` on a field no accessibility action writes, as Chromium's on Linux
//! (`Capabilities::typed`): drive mode replaces its text from the keyboard,
//! as a person would.
//!
//! The field is given the keyboard, and only once it reads as the one that
//! has it is its text selected and the new one typed. The gate judged the
//! line as it judges `type`: a password waits for a yes. A line break or a
//! tab would press a button or leave the field, which nobody judged, so a
//! text with one is refused before anything is typed.
//!
//! The next line may act through accessibility, which overtakes keys the
//! app has not read yet. So the line waits until the field reads as the
//! text, and no longer than `LOOKS`: one that writes a number its own way,
//! or a password, never does.

use std::time::Duration;

use super::admit::Step;
use super::choose::Act;
use super::fresh::Spot;
use super::front;
use crate::actions::KeyPress;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Element;
use crate::platform::{ElementAction, Platform, WindowHandle};

const LOOKS: usize = 10;
const PAUSE: Step<'_> = Step::Wait(Duration::from_millis(100));

/// Whether `set` with `text` can run on such a field.
pub(super) fn offered(mode: Mode, text: &str, field: &Element) -> Result<(), Error> {
    let id = field.id;
    if mode == Mode::Background {
        return Err(Error::new(
            ErrorCode::NeedsDrive,
            format!("#{id} takes text from the keyboard only, so only drive mode sets it"),
        ));
    }
    if text.contains(['\n', '\r', '\t']) {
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
    let id = on.element.id;
    front::check(platform, window, &[])?;
    let focus = Step::Act {
        handle: on.handle,
        action: ElementAction::Focus,
    };
    act(platform, &focus, None)?;
    let mut looks = 1;
    while !read(platform, on)?.state.focused {
        if looks == LOOKS {
            return Err(Error::new(
                ErrorCode::Refused,
                format!("#{id} did not take the keyboard, and nothing was typed"),
            ));
        }
        act(platform, &PAUSE, None)?;
        looks += 1;
    }
    let keyboard = Some(platform.keyboard_in(window)?);
    press(platform, "ctrl+a", keyboard, act)?;
    if text.is_empty() {
        press(platform, "delete", keyboard, act)?;
    } else {
        act(platform, &Step::Type { text, on: None }, keyboard)?;
    }
    let mut now = None;
    for look in 0..LOOKS {
        if look > 0 {
            act(platform, &PAUSE, None)?;
        }
        now = read(platform, on)
            .map_err(|error| error.context("the text was typed, and may be in the field"))?
            .value;
        if now.as_deref() == Some(text) {
            return Ok(());
        }
    }
    if now.is_none() || now != on.element.value {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Unsupported,
        format!("the text was typed, and #{id} reads as it did before; observe again"),
    ))
}

/// The field as it is now, without the text of one that is a secret.
fn read(platform: &mut dyn Platform, on: &Spot) -> Result<Element, Error> {
    let now = platform.element(on.handle)?;
    Ok(Element::read(on.element.id, on.element.depth, now))
}

fn press(
    platform: &mut dyn Platform,
    key: &str,
    keyboard: Option<WindowHandle>,
    act: &mut Act<'_>,
) -> Result<(), Error> {
    let presses = [KeyPress::parse(key)?];
    let step = Step::Key {
        presses: &presses,
        on: None,
    };
    act(platform, &step, keyboard)
}
