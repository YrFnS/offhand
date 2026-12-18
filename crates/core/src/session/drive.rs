//! Drive mode: real pointer and keyboard input.

use std::iter;
use std::time::Duration;

use super::admit::Step;
use super::fresh::Spot;
use super::held::Held;
use crate::actions::{Button, Modifiers};
use crate::error::{Error, ErrorCode};
use crate::platform::{InputEvent, InputKey, Modifier, Platform};

pub(super) fn perform(
    platform: &mut dyn Platform,
    step: &Step<'_>,
    pause: &mut dyn FnMut(&mut dyn Platform, Duration) -> Result<(), Error>,
) -> Result<(), Error> {
    // The whole line is laid out before its first event is posted, so an
    // element with no place on screen stops the line with nothing done.
    let events = match step {
        Step::Act { handle, action } => return platform.act(*handle, action),
        Step::Wait(time) => return pause(platform, *time),
        Step::Approved => return Ok(()),
        Step::Click {
            on,
            button,
            double,
            modifiers,
        } => {
            let click = [
                InputEvent::ButtonDown(*button),
                InputEvent::ButtonUp(*button),
            ];
            let mut events = vec![centre(on)?];
            events.extend(holding(*modifiers, click, if *double { 2 } else { 1 }));
            events
        }
        Step::Move { to } => vec![centre(to)?],
        Step::Drag { from, to } => vec![
            centre(from)?,
            InputEvent::ButtonDown(Button::Left),
            centre(to)?,
            InputEvent::ButtonUp(Button::Left),
        ],
        Step::Scroll {
            on,
            direction,
            amount,
        } => {
            let mut events = Vec::new();
            if let Some(on) = on {
                events.push(centre(on)?);
            }
            events.push(InputEvent::Wheel {
                direction: *direction,
                amount: *amount,
            });
            events
        }
        Step::Type { text } => vec![InputEvent::Text((*text).to_owned())],
        Step::Key { presses } => presses
            .iter()
            .flat_map(|press| {
                let key = InputKey::Key(press.combo.key);
                let tap = [InputEvent::KeyDown(key), InputEvent::KeyUp(key)];
                holding(press.combo.modifiers, tap, usize::from(press.repeat))
            })
            .collect(),
    };
    // Every event goes through the guard, so nothing stays held down.
    let mut held = Held::new(platform);
    events.iter().try_for_each(|event| held.post(event))
}

/// A press and its release, `times` over, with the modifiers pressed before
/// and released after in the reverse order.
fn holding(modifiers: Modifiers, tap: [InputEvent; 2], times: usize) -> Vec<InputEvent> {
    let keys: Vec<InputKey> = [
        (modifiers.ctrl, Modifier::Ctrl),
        (modifiers.shift, Modifier::Shift),
        (modifiers.alt, Modifier::Alt),
        (modifiers.meta, Modifier::Meta),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .map(|(_, modifier)| InputKey::Modifier(modifier))
    .collect();
    let down = keys.iter().copied().map(InputEvent::KeyDown);
    let up = keys.iter().rev().copied().map(InputEvent::KeyUp);
    let taps = iter::repeat_n(tap, times).flatten();
    down.chain(taps).chain(up).collect()
}

/// A pointer move to the middle of the element.
fn centre(spot: &Spot) -> Result<InputEvent, Error> {
    let nowhere = || {
        Error::new(
            ErrorCode::Refused,
            format!("#{} has no place on screen", spot.element.id),
        )
    };
    // An empty rectangle has no middle inside the element.
    let bounds = spot
        .element
        .bounds
        .filter(|bounds| bounds.width > 0 && bounds.height > 0)
        .ok_or_else(nowhere)?;
    let middle = |start: i32, size: u32| {
        i32::try_from(i64::from(start) + i64::from(size / 2))
            .ok()
            .ok_or_else(nowhere)
    };
    Ok(InputEvent::PointerMove {
        x: middle(bounds.x, bounds.width)?,
        y: middle(bounds.y, bounds.height)?,
    })
}
