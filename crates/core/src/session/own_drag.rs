//! A `drag` on the agent's own desktop: the left button goes down where the
//! line starts, the pointer moves to its end in steps, and the button goes
//! up there, each as a posted message of its own (`own_input`).
//!
//! The app can answer the press or a move with something else at the end, a
//! place to drop on that is named with a risk word for one. So what is there
//! is judged once more before the button goes up.
//!
//! The button is let go however the line ends: by its own last step, or by
//! `Held` when the end is no longer what was judged, when the person stops
//! the session, when the watch window goes, when a menu opens or another
//! window comes over the end, on an error and on a panic. The pointer then
//! goes back to where the button went down, and the button up at a point
//! that no display shows (`DragPart::LetGo`). Nothing was judged where the
//! drag had got to, and an app can drop on what the last move was over, not
//! on what the button comes up over: a page did, on a button that had come
//! over the end.
//!
//! What is promised: the button goes up only over an end that was judged
//! just before. What is not: that a move does nothing. An app hears each,
//! and can act on it with the button still down, as a slider does, a list
//! that sorts itself on the way, or a place that takes what is only held
//! over it. What lies on the way is judged by nobody, and neither is what
//! comes over the end after the press until the moves have reached it. Nor
//! is it judged again what the start is by the time the pointer is back.
//!
//! None runs while a menu is open, on the menu's own items neither: a menu
//! chooses the item a button goes up on.

use std::time::Duration;

use super::menu::{self, Sends};
use super::own_mouse::{aim, lands};
use super::own_post::shown;
use super::point::Place;
use super::stop_key::StopKey;
use super::travel::{self, way};
use crate::error::Error;
use crate::platform::{DragPart, Platform, Posted, WindowHandle};
use crate::safety::RiskRules;

/// How fast the pointer of a drag goes, in screen points a second, unless
/// `drive.pointer_speed` says another speed. That one is 0 by default, a jump,
/// and an app that is posted a jump sees no drag.
const SPEED: u32 = 1_500;

/// How long an app is given to act on the press and the moves before what is
/// at the end is judged for the drop: a browser answers for a busy page with
/// what was there before.
// Fixed: 0 would drop on what nobody judged. No double click bounds it, as it
// does the wait of `own_mouse`. After 100 ms a page that was busy for 400 ms
// was dropped on, 3 times of 3.
const ANSWERS: Duration = Duration::from_millis(500);

/// A button that is down in `window` since a press at `start`, last moved
/// to `at`. Dropping it while the button is down lets it go.
struct Held<'a> {
    platform: &'a mut dyn Platform,
    window: WindowHandle,
    start: (i32, i32),
    at: (i32, i32),
    down: bool,
}

impl Held<'_> {
    fn post(&mut self, at: (i32, i32), part: DragPart) -> Result<(), Error> {
        // Owed before the press is posted, and until a release went through.
        self.down = true;
        let (x, y) = at;
        self.platform
            .post(self.window, &Posted::Drag { x, y, part })?;
        let ends = matches!(part, DragPart::Release | DragPart::LetGo);
        (self.at, self.down) = (at, !ends);
        Ok(())
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        if self.down {
            // Nothing more can be done about a release that is not taken.
            let _ = self.post(self.start, DragPart::LetGo);
        }
    }
}

/// Posts a drag from `from` to `to`, which are both in the session's
/// window or both in one that it owns (`own_input::performs`). Before each
/// step the stop key is looked at, the person must be shown the desktop,
/// no menu may be open, and the window must show at the end. What is at
/// each end is held to `rules` once more before the press, and what is at
/// the end before the release too (`lands`).
pub(super) fn drag(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    (from, to): (&Place, &Place),
    (rules, speed): (&RiskRules, u32),
    stop_key: &mut StopKey,
    sleep: &mut dyn FnMut(Duration),
) -> Result<(), Error> {
    let speed = if speed == 0 { SPEED } else { speed };
    let (start, window) = aim(platform, window, from)?;
    let (end, _) = aim(platform, Some(window), to)?;
    let clear = |platform: &mut dyn Platform| {
        shown(platform)?;
        menu::clear(platform, window, Sends::Drag)?;
        travel::shows(platform, window, end.0, end.1)
    };
    let moves = way(start, end, speed).into_iter();
    let steps = moves.map(|(wait, at)| (wait, at, DragPart::Move)).chain([(
        ANSWERS,
        end,
        DragPart::Release,
    )]);
    lands(platform, window, from, start, rules)?;
    lands(platform, window, to, end, rules)?;
    // Last: the app can take its time to answer the two above.
    clear(platform)?;
    let mut held = Held {
        platform,
        window,
        start,
        at: start,
        down: false,
    };
    held.post(start, DragPart::Press)?;
    for (wait, at, part) in steps {
        stop_key
            .wait(held.platform, wait, sleep)
            .and_then(|()| match part {
                DragPart::Release => lands(held.platform, window, to, end, rules),
                DragPart::Press | DragPart::Move | DragPart::LetGo => Ok(()),
            })
            .and_then(|()| clear(held.platform))
            .and_then(|()| held.post(at, part))
            .map_err(|error| {
                let (x, y) = held.at;
                let end = match held.post(start, DragPart::LetGo) {
                    Ok(()) => "the pointer went back to its start and the button up off the screen",
                    Err(_) => "its window took no release of the button",
                };
                let cut = format!(
                    "the drag was cut short at the screen point {x},{y}, and {end}. What the app \
                     did as the pointer moved can stay: "
                );
                Error::new(error.code, cut + &error.message)
            })?;
    }
    Ok(())
}
