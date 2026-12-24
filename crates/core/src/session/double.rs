//! The second press of a double click on the person's desktop. The first can
//! put another button under the pointer, so it is judged again between them.

use std::time::Duration;

use super::fresh;
use super::own_mouse;
use super::own_post::after;
use super::point::Place;
use crate::error::Error;
use crate::platform::{Platform, RawElement, WindowHandle};
use crate::safety::RiskRules;

/// How long an app is given to act on the first press. With the look it stays
/// under the 400 ms GTK and Qt give a double click, and the 500 of Windows.
// shortcut: a constant, and an app that acts later puts what it likes there;
// read the system's own double click time when a longer wait is needed.
pub(super) const ANSWERS: Duration = Duration::from_millis(200);

/// Where a double click presses, and what was there before its first press.
pub(super) struct Second<'a> {
    on: &'a Place,
    window: WindowHandle,
    at: (i32, i32),
    was: Option<RawElement>,
}

impl<'a> Second<'a> {
    pub fn before(
        platform: &mut dyn Platform,
        window: WindowHandle,
        on: &'a Place,
        at: (i32, i32),
    ) -> Self {
        let owned = match on {
            Place::Element(spot) => spot.window,
            Place::Point(..) => None,
        };
        let window = owned.unwrap_or(window);
        let was = platform.element_at(window, at.0, at.1).ok().flatten();
        Self {
            on,
            window,
            at,
            was,
        }
    }

    /// `refused` or `stale_ref` when the second press would act on something
    /// nobody judged (`own_mouse::lands`). What the first press left as it was
    /// passes. No question is asked here: the answer would come too late for
    /// the two presses to be one double click.
    pub fn check(&self, platform: &mut dyn Platform, rules: &RiskRules) -> Result<(), Error> {
        let now = platform.element_at(self.window, self.at.0, self.at.1);
        let name = |one: &RawElement| one.name.clone();
        let judged = match (&self.was, now.ok().flatten(), self.on) {
            (Some(was), Some(now), _) if name(was) == name(&now) => Ok(()),
            // The platform names nothing at the point, so the element says
            // itself whether it is still the one that was judged.
            (None, None, Place::Element(spot)) => fresh::there(platform, spot),
            _ => own_mouse::lands(platform, self.window, self.on, self.at, rules),
        };
        judged.map_err(|error| after(1, 2, "clicks", error))
    }
}
