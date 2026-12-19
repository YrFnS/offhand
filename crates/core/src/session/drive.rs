//! Drive mode: real pointer and keyboard input.

use std::iter;
use std::time::Duration;

use super::admit::Step;
use super::fresh::Spot;
use super::front::{self, Aim};
use super::held::Held;
use super::pause::Pause;
use super::point::{self, Place};
use super::state;
use super::stop_key::StopKey;
use super::travel;
use crate::actions::{Button, Modifiers};
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::platform::{InputEvent, InputKey, Modifier, Platform, WindowHandle};

pub(super) fn perform(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    step: &Step<'_>,
    limits: &Limits,
    stop_key: &mut StopKey,
    person: &mut Pause,
    sleep: &mut dyn FnMut(Duration),
) -> Result<(), Error> {
    // The line's checks may have asked the person and waited for them.
    person.check(platform)?;
    // The whole line is laid out before its first event is posted, so an
    // element with no place on screen stops the line with nothing done.
    let (mut aims, mut points) = (Vec::new(), Vec::new());
    let mut centre = |place: &Place| {
        let (x, y) = match place {
            Place::Element(spot) => {
                let aim = middle(spot)?;
                aims.push(aim);
                (aim.x, aim.y)
            }
            Place::Point(at) => {
                points.push(*at);
                (at.x, at.y)
            }
        };
        Ok::<_, Error>(InputEvent::PointerMove { x, y })
    };
    let events = match step {
        Step::Act { handle, action } => return platform.act(*handle, action),
        // Accessibility actions and reads, as in background mode.
        Step::Check { on, checked } => {
            let mut wait = |platform: &mut dyn Platform, time| {
                person.wait(platform, stop_key, time, &mut *sleep)
            };
            return state::check(platform, on, *checked, limits, &mut wait);
        }
        Step::Wait(time) => return person.wait(platform, stop_key, *time, sleep),
        Step::Approved | Step::Already => return Ok(()),
        // The platform changes the window, which need not be in front; the
        // one key `window front` may post is the module's own affair.
        Step::Window(change) => {
            return super::window::drive(platform, window, *change, stop_key, person);
        }
        // The platform opens it: no input is posted, and the session's
        // window need not be in front.
        Step::Open(target) => return platform.open(target, limits.open_names),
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
        // The wheel turns under the pointer, and only a place the line
        // names can be held to the session's window.
        Step::Scroll { on: None, .. } => {
            return Err(Error::new(
                ErrorCode::Refused,
                "a scroll that names no place turns the wheel wherever the pointer is, which \
                 may be over another window; name an element or a point, as in `scroll #20 down`",
            ));
        }
        Step::Scroll {
            on: Some(on),
            direction,
            amount,
        } => vec![
            centre(on)?,
            InputEvent::Wheel {
                direction: *direction,
                amount: *amount,
            },
        ],
        // One event for each character, so a stop is seen between two. A
        // line break written as two characters is still one.
        Step::Type { text, .. } => text
            .replace("\r\n", "\n")
            .chars()
            .map(|typed| InputEvent::Text(typed.to_string()))
            .collect(),
        Step::Key { presses, .. } => presses
            .iter()
            .flat_map(|press| {
                let key = InputKey::Key(press.combo.key);
                let tap = [InputEvent::KeyDown(key), InputEvent::KeyUp(key)];
                holding(press.combo.modifiers, tap, usize::from(press.repeat))
            })
            .collect(),
    };
    // Every event goes through the guard, so nothing stays held down. The
    // stop key is looked at before each one: the person's stop ends the
    // line there, with the rest of it unposted, and the guard lets go of
    // what is down. The window is read before each one too, last of all,
    // so what it says is as fresh as it can be when the event goes out: a
    // person who brings another window forward while a line types gets
    // none of the rest of it.
    //
    // A pointer move travels in steps when the setting says so, each one
    // an event that waits its turn and is looked at as any is.
    let window = window.ok_or_else(super::own_desktop::no_window)?;
    let events = travel::lay_out(platform, window, person.pointer_speed(), events);
    let mut held = Held::new(platform);
    events.iter().try_for_each(|timed| {
        if !timed.wait.is_zero() {
            sleep(timed.wait);
        }
        stop_key.check(held.platform())?;
        // And so does their own mouse or keyboard.
        person.check(held.platform())?;
        let bounds = front::check(held.platform(), window, &aims)?;
        // shortcut: a line that names a point lists the windows twice for
        // each event, above and here; hand `front` the points if that costs.
        point::check(held.platform(), window, &points)?;
        let event = &timed.event;
        if let (true, InputEvent::PointerMove { x, y }) = (timed.on_the_way, event) {
            travel::inside(bounds, *x, *y)?;
            travel::shows(held.platform(), window, *x, *y)?;
        }
        stop_key.posting(event, || held.post(event), sleep)
    })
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

/// The middle of the element, where the pointer goes.
pub(super) fn middle(spot: &Spot) -> Result<Aim, Error> {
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
    let half = |start: i32, size: u32| {
        i32::try_from(i64::from(start) + i64::from(size / 2))
            .ok()
            .ok_or_else(nowhere)
    };
    Ok(Aim {
        id: spot.element.id,
        x: half(bounds.x, bounds.width)?,
        y: half(bounds.y, bounds.height)?,
    })
}
