//! What one event of the server means to the question: an answer, a reason
//! to draw again, or nothing. Only a person's button press and release,
//! after a grace time, answer (see `dialog` for who counts).

use std::time::{Duration, Instant};

use offhand_core::platform::Answer;
use x11rb::protocol::Event;

use crate::dialog::Shown;
use crate::dialog_paint::{Button, button_at};
use crate::xinput::Devices;

/// How long after the window is on the screen a press is ignored, and its
/// release with it. It guards the person's own double click or a click
/// aimed at what was under the window a moment ago, which would otherwise
/// land on a button the window opened under the pointer. A caller of
/// offhand can open the question at a time it picks, so no press this early
/// is believed. The orchestrator may want it a setting.
pub(crate) const GRACE: Duration = Duration::from_millis(500);

/// What the question has seen so far.
#[derive(Default)]
pub(crate) struct Seen {
    /// The button the press that is held went down on.
    pub(crate) pressed: Option<Button>,
    /// When the window was first drawn on the screen.
    pub(crate) shown: Option<Instant>,
}

pub(crate) enum Verdict {
    Answer(Answer),
    Redraw,
    Nothing,
}

pub(crate) fn judge(
    event: &Event,
    shown: &Shown,
    devices: &Devices,
    (width, height): (i32, i32),
    seen: &mut Seen,
) -> Verdict {
    let fp = |value: i32| value >> 16;
    let settled = |seen: &Seen| seen.shown.is_some_and(|at| at.elapsed() >= GRACE);
    if let Event::Expose(expose) = event {
        if expose.window != shown.window {
            return Verdict::Nothing;
        }
        seen.shown.get_or_insert_with(Instant::now);
        return if expose.count == 0 {
            Verdict::Redraw
        } else {
            Verdict::Nothing
        };
    }
    if let Event::DestroyNotify(gone) = event {
        return if gone.window == shown.window {
            Verdict::Answer(Answer::No)
        } else {
            Verdict::Nothing
        };
    }
    if let Event::ClientMessage(message) = event {
        // The only protocol the window offers is WM_DELETE_WINDOW.
        let closes = message.window == shown.window
            && message.format == 32
            && message.data.as_data32()[0] == shown.delete;
        return if closes {
            Verdict::Answer(Answer::No)
        } else {
            Verdict::Nothing
        };
    }
    if let Event::XinputButtonPress(press) = event {
        seen.pressed = None;
        let counts = press.event == shown.window
            && press.detail == 1
            && settled(seen)
            && devices.person(&shown.own, press.deviceid, press.sourceid);
        if counts {
            seen.pressed = button_at(width, height, fp(press.event_x), fp(press.event_y));
        }
        return Verdict::Nothing;
    }
    if let Event::XinputButtonRelease(release) = event {
        let counts = release.event == shown.window
            && release.detail == 1
            && settled(seen)
            && devices.person(&shown.own, release.deviceid, release.sourceid);
        if !counts {
            return Verdict::Nothing;
        }
        let at = button_at(width, height, fp(release.event_x), fp(release.event_y));
        return match (seen.pressed.take(), at) {
            (Some(Button::Yes), Some(Button::Yes)) => Verdict::Answer(Answer::Yes),
            (Some(Button::No), Some(Button::No)) => Verdict::Answer(Answer::No),
            _ => Verdict::Nothing,
        };
    }
    Verdict::Nothing
}
