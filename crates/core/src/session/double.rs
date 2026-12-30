//! The second press of a double click on the person's desktop. The first can
//! put another button under the pointer, so it is judged again between them.

use std::cell::Cell;
use std::time::{Duration, Instant};

use super::own_mouse;
use super::own_post::after;
use super::point::Place;
use crate::error::{Error, ErrorCode};
use crate::perception::Role;
use crate::platform::{InputEvent, Platform, RawElement, WindowHandle};
use crate::safety::RiskRules;

/// How long an app is given to act on the first press. With the looks it stays
/// under the 400 ms GTK and Qt give a double click, and the 500 of Windows.
// Fixed: the system's own double click time bounds it. An app that acts later
// puts what it likes there.
const ANSWERS: Duration = Duration::from_millis(200);
/// All the time there is from the first press on, of which a slow look
/// leaves less to wait: a platform asks Chromium until it can trust the
/// answer, on Windows for 280 ms. So does what went by since that press: its
/// release and the checks before it, and on Linux the time the button stays
/// down (`drive.button_down_millis`). What judges the second press and the
/// checks before it is posted come after the wait, and are not counted.
const ROOM: Duration = Duration::from_millis(350);

type Wait<'a> = dyn FnMut(&mut dyn Platform, Duration) -> Result<(), Error> + 'a;

/// Where a double click presses, and what was there before its first press.
pub(super) struct Second<'a> {
    on: &'a Place,
    window: WindowHandle,
    at: (i32, i32),
    was: Vec<RawElement>,
    /// How long the platform took to say so.
    took: Duration,
    /// When the first press went out.
    pressed: Cell<Option<Instant>>,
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
        let was = platform.said_at(window, at.0, at.1).unwrap_or_default();
        let took = began.elapsed();
        Self {
            on,
            window,
            at,
            was,
            took,
            pressed: Cell::new(None),
        }
    }

    /// `event` is about to be posted: the first press starts the clock.
    pub fn posting(&self, event: &InputEvent) {
        if matches!(event, InputEvent::ButtonDown(_)) && self.pressed.get().is_none() {
            self.pressed.set(Some(Instant::now()));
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
        let since = self.pressed.get().map_or(Duration::ZERO, |at| at.elapsed());
        let room = ROOM.saturating_sub(self.took).saturating_sub(since);
        wait(platform, room.min(ANSWERS))?;
        let now = platform.said_at(self.window, x, y).unwrap_or_default();
        self.judge(platform, &now, rules)
            .map_err(|error| after(1, 2, "clicks", error))
    }

    fn judge(
        &self,
        platform: &mut dyn Platform,
        now: &[RawElement],
        rules: &RiskRules,
    ) -> Result<(), Error> {
        // The element says itself what it is by now: the look can end at a part
        // of it that has no name, as at the text a link is around.
        if let Place::Element(spot) = self.on {
            let here = |one: &RawElement| {
                let place = one.bounds;
                place.is_some_and(|place| place.holds(self.at.0, self.at.1))
            };
            let nameless = |all: &[RawElement]| all.iter().all(|one| one.name.is_empty());
            let itself = platform.element(spot.handle).ok().filter(here);
            if itself.is_some() {
                let there = (self.at, itself.as_ref());
                own_mouse::lands_on(platform, self.window, self.on, there, rules)?;
            } else if nameless(&self.was) && nameless(now) {
                return Err(Error::new(
                    ErrorCode::StaleRef,
                    format!(
                        "#{} is no longer where it was; observe again",
                        spot.element.id
                    ),
                ));
            }
            if self.was.is_empty() && now.is_empty() {
                return Ok(());
            }
        }
        if now.is_empty() {
            return own_mouse::lands_on(platform, self.window, self.on, (self.at, None), rules);
        }
        let judge = |one: &RawElement| {
            own_mouse::lands_on(platform, self.window, self.on, (self.at, Some(one)), rules)
        };
        new(&self.was, now, rules).into_iter().try_for_each(judge)
    }
}

/// Those of `now` that `was` does not hold already. The one the press lands on
/// is held to the one it landed on before, never to a region around that one: a
/// button "Delete account" can come up in a region of that name. What is around
/// it is new when there are more of its role and name than there were.
fn new<'a>(was: &[RawElement], now: &'a [RawElement], rules: &RiskRules) -> Vec<&'a RawElement> {
    let named = |one: Option<&RawElement>| one.map(|one| one.name.clone());
    let front = front(now).filter(|_| named(front(now)) != named(front(was)));
    let count = |all: &[RawElement], one: &RawElement| {
        let alike = |other: &&RawElement| (other.role, &other.name) == (one.role, &one.name);
        all.iter().filter(alike).count()
    };
    // A row says what is in it, so the same one can change its name when it is
    // read. Another row of the same risk word is another one all the same.
    let renamed = |one: &RawElement| {
        let same = |old: &&RawElement| {
            old.identity.is_some() && (old.identity, old.role) == (one.identity, one.role)
        };
        let old = was.iter().find(same).filter(|_| !pressed(one));
        old.is_some_and(|old| rules.risky_word(&old.name) == rules.risky_word(&one.name))
    };
    let more = now.iter().skip(1);
    let more = more.filter(|one| count(now, one) > count(was, one) && !renamed(one));
    front.into_iter().chain(more).collect()
}

/// The one a press on the first of `all` lands on: the link or button around a
/// part that has no name, and else the part itself.
fn front(all: &[RawElement]) -> Option<&RawElement> {
    let first = all.first()?;
    let named = all.iter().find(|one| !one.name.is_empty());
    let around = named.filter(|one| first.name.is_empty() && pressed(one));
    around.or(Some(first))
}

const fn pressed(one: &RawElement) -> bool {
    matches!(one.role, Role::Button | Role::Link | Role::MenuItem)
}
