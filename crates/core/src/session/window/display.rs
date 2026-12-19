//! The rule that holds a window to a display: a `window move` or a
//! `window resize` leaves enough of it on one display to be seen and
//! brought back, and asks for no rectangle larger than the displays
//! together.

use crate::actions::WindowChange;
use crate::error::{Error, ErrorCode};
use crate::perception::Bounds;
use crate::platform::{Display, Platform};

/// The least width and height, in screen points, of the part of the
/// window that `window move` and `window resize` leave on one display.
// shortcut: a constant; make it a `[limits]` setting when someone wants a
// window parked further off a display, or held further onto one.
pub(super) const SHOWN_LEAST: u32 = 64;

/// `refused` when the rectangle `asked` for the window would show too
/// little of it on every display, or is larger than the displays together.
pub(super) fn on_a_display(
    platform: &mut dyn Platform,
    change: WindowChange,
    asked: Bounds,
) -> Result<(), Error> {
    let displays = platform.displays()?;
    let refused = |why: String| {
        Err(Error::new(
            ErrorCode::Refused,
            format!("`window {change}` {why}. Nothing was changed"),
        ))
    };
    if displays.is_empty() {
        return refused("cannot be held to a display: the desktop lists none".to_owned());
    }
    // How much of `asked` lies inside `display`, across and down.
    let shared = |display: &Display| {
        let side = |from: i32, size: u32, of: i32, of_size: u32| {
            let (from, of) = (i64::from(from), i64::from(of));
            (from + i64::from(size)).min(of + i64::from(of_size)) - from.max(of)
        };
        let on = display.bounds;
        (
            side(asked.x, asked.width, on.x, on.width),
            side(asked.y, asked.height, on.y, on.height),
        )
    };
    let edges = |start: fn(&Bounds) -> (i32, u32)| {
        let sides = displays.iter().map(|display| start(&display.bounds));
        let ends = sides
            .clone()
            .map(|(at, size)| i64::from(at) + i64::from(size));
        let from = sides.map(|(at, _)| i64::from(at)).min().unwrap_or(0);
        ends.max().unwrap_or(0) - from
    };
    let (wide, high) = (
        edges(|bounds| (bounds.x, bounds.width)),
        edges(|bounds| (bounds.y, bounds.height)),
    );
    if i64::from(asked.width) > wide || i64::from(asked.height) > high {
        return refused(format!(
            "asks for a window of {} by {}, larger than the displays together, which are {wide} \
             by {high}",
            asked.width, asked.height
        ));
    }
    let least = i64::from(SHOWN_LEAST);
    let shows = |display: &Display| {
        let (across, down) = shared(display);
        across >= least && down >= least
    };
    if displays.iter().any(shows) {
        return Ok(());
    }
    refused(format!(
        "would leave the window at {},{}, {} by {}, with less than {SHOWN_LEAST} by {SHOWN_LEAST} \
         screen points of it on any display, where nobody could see it or bring it back",
        asked.x, asked.y, asked.width, asked.height
    ))
}
