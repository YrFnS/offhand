//! A `drag` on the agent's own desktop: the left button goes down where the
//! line starts, the pointer moves to its end in steps, and the button goes
//! up there, each as a posted message of its own (`own_input`).
//!
//! The button is let go however the line ends: by its own last step, or by
//! `Held` when the person stops the session, when the watch window goes,
//! when a menu opens or another window comes over the end, on an error and
//! on a panic. It then goes up where the drag had got to, and the app takes
//! that as the end of the drag, as it does when a hand lets go early.
//!
//! None runs while a menu is open, on the menu's own items neither: a menu
//! chooses the item a button goes up on.

use std::time::Duration;

use super::menu::{self, Sends};
use super::own_post::{aim, lands, shown};
use super::point::Place;
use super::stop_key::StopKey;
use super::travel::{self, STEP, way};
use crate::error::Error;
use crate::platform::{DragPart, Platform, Posted, WindowHandle};
use crate::safety::RiskRules;

/// How fast the pointer of a drag goes, in screen points a second.
// shortcut: a constant; make it a setting when an app needs a slower hand.
const SPEED: u32 = 1_500;

/// A button that is down in `window` since a press, last moved to `at`.
/// Dropping it while the button is down posts the release.
struct Held<'a> {
    platform: &'a mut dyn Platform,
    window: WindowHandle,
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
        (self.at, self.down) = (at, part != DragPart::Release);
        Ok(())
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        if self.down {
            // Nothing more can be done about a release that is not taken.
            let _ = self.post(self.at, DragPart::Release);
        }
    }
}

/// Posts a drag from `from` to `to`, which are both in the session's
/// window or both in one that it owns (`own_input::performs`). Before each
/// step the stop key is looked at, the person must be shown the desktop,
/// no menu may be open, and the window must show at the end. What is at
/// each end is held to `rules` once more before the press (`lands`).
pub(super) fn drag(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    (from, to): (&Place, &Place),
    rules: &RiskRules,
    stop_key: &mut StopKey,
    sleep: &mut dyn FnMut(Duration),
) -> Result<(), Error> {
    let (start, window) = aim(platform, window, from)?;
    let (end, _) = aim(platform, Some(window), to)?;
    let clear = |platform: &mut dyn Platform| {
        shown(platform)?;
        menu::clear(platform, window, Sends::Drag)?;
        travel::shows(platform, window, end.0, end.1)
    };
    let moves = way(start, end, SPEED).into_iter();
    let steps =
        moves
            .map(|(wait, at)| (wait, at, DragPart::Move))
            .chain([(STEP, end, DragPart::Release)]);
    lands(platform, window, from, start, rules)?;
    lands(platform, window, to, end, rules)?;
    // Last: the app can take its time to answer the two above.
    clear(platform)?;
    let mut held = Held {
        platform,
        window,
        at: start,
        down: false,
    };
    held.post(start, DragPart::Press)?;
    for (wait, at, part) in steps {
        stop_key
            .wait(held.platform, wait, sleep)
            .and_then(|()| clear(held.platform))
            .and_then(|()| held.post(at, part))
            .map_err(|error| {
                let (x, y) = held.at;
                let cut = "the drag was cut short, and the button was let go at the screen point";
                Error::new(error.code, format!("{cut} {x},{y}: {}", error.message))
            })?;
    }
    Ok(())
}
