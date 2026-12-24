//! The second press of a double click on the person's desktop. The first can
//! put another button under the pointer, so it is judged again between them.

use std::time::{Duration, Instant};

use super::own_mouse;
use super::own_post::after;
use super::point::Place;
use crate::error::{Error, ErrorCode};
use crate::platform::{Platform, RawElement, WindowHandle};
use crate::safety::RiskRules;

/// How long an app is given to act on the first press. With the looks it stays
/// under the 400 ms GTK and Qt give a double click, and the 500 of Windows.
// shortcut: a constant, and an app that acts later puts what it likes there;
// read the system's own double click time when a longer wait is needed.
const ANSWERS: Duration = Duration::from_millis(200);
/// The end of that time, after a first look: Chromium answers one with what
/// it knew, and only then asks the page.
const SETTLES: Duration = Duration::from_millis(50);
/// All the time there is, of which a slow look leaves less to wait. Windows
/// asks a Chromium window until its answer stays, for 280 ms.
const ROOM: Duration = Duration::from_millis(350);

type Wait<'a> = dyn FnMut(&mut dyn Platform, Duration) -> Result<(), Error> + 'a;

/// Where a double click presses, and what was there before its first press.
pub(super) struct Second<'a> {
    on: &'a Place,
    window: WindowHandle,
    at: (i32, i32),
    was: Option<RawElement>,
    /// How long the platform took to say so.
    took: Duration,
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
        let began = Instant::now();
        let was = platform.said_at(window, at.0, at.1).ok().flatten();
        let took = began.elapsed();
        Self {
            on,
            window,
            at,
            was,
            took,
        }
    }

    /// `refused` or `stale_ref` when the second press would act on something
    /// nobody judged. What the first press left as it was passes, and so does
    /// what matches no risk word. No question is asked here: the answer would
    /// come too late for the two presses to be one double click.
    pub fn check(
        &self,
        platform: &mut dyn Platform,
        rules: &RiskRules,
        wait: &mut Wait<'_>,
    ) -> Result<(), Error> {
        let (x, y) = self.at;
        if self.took < SETTLES {
            wait(platform, ANSWERS - SETTLES)?;
            // What it says is of no use yet (`SETTLES`).
            let _ = platform.said_at(self.window, x, y);
            wait(platform, SETTLES)?;
        } else {
            wait(platform, ROOM.saturating_sub(self.took).min(ANSWERS))?;
        }
        let now = platform.said_at(self.window, x, y).ok().flatten();
        self.judge(platform, now.as_ref(), rules)
            .map_err(|error| after(1, 2, "clicks", error))
    }

    fn judge(
        &self,
        platform: &mut dyn Platform,
        now: Option<&RawElement>,
        rules: &RiskRules,
    ) -> Result<(), Error> {
        let same = |was: &RawElement| now.is_some_and(|now| now.name == was.name);
        if self.was.as_ref().is_some_and(same) {
            return Ok(());
        }
        // The platform names nothing at the point, so the element says itself
        // what it is by now, and whether it is still there.
        if let (None, None, Place::Element(spot)) = (&self.was, now, self.on) {
            let itself = platform.element(spot.handle)?;
            if !itself
                .bounds
                .is_some_and(|at| at.holds(self.at.0, self.at.1))
            {
                return Err(Error::new(
                    ErrorCode::StaleRef,
                    format!(
                        "#{} is no longer where it was; observe again",
                        spot.element.id
                    ),
                ));
            }
            let there = (self.at, Some(&itself));
            return own_mouse::lands_on(platform, self.window, self.on, there, rules);
        }
        own_mouse::lands_on(platform, self.window, self.on, (self.at, now), rules)
    }
}
