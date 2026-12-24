//! The second press of a double click on the person's desktop. The first can
//! put another button under the pointer, so it is judged again between them.

use std::time::{Duration, Instant};

use super::own_mouse;
use super::own_post::after;
use super::point::Place;
use crate::error::{Error, ErrorCode};
use crate::perception::Role;
use crate::platform::{Platform, RawElement, WindowHandle};
use crate::safety::RiskRules;

/// How long an app is given to act on the first press. With the looks it stays
/// under the 400 ms GTK and Qt give a double click, and the 500 of Windows.
// shortcut: a constant, and an app that acts later puts what it likes there;
// read the system's own double click time when a longer wait is needed.
const ANSWERS: Duration = Duration::from_millis(200);
/// All the time there is, of which a slow look leaves less to wait: a
/// platform asks Chromium until it can trust the answer, on Windows for 280 ms.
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
        wait(platform, ROOM.saturating_sub(self.took).min(ANSWERS))?;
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
/// it is new when there is more of its kind than there was.
fn new<'a>(was: &[RawElement], now: &'a [RawElement], rules: &RiskRules) -> Vec<&'a RawElement> {
    let named = |one: Option<&RawElement>| one.map(|one| one.name.clone());
    let front = front(now).filter(|_| named(front(now)) != named(front(was)));
    // Each name is held to the words once: that takes a while, and the second
    // press must not come late. What matches none is let through anyway.
    // A row says what is in it and changes its name when it is read, so all but
    // links and buttons are told apart by the risk word alone.
    let kind = |one: &RawElement| {
        let word = rules.risky_word(&one.name)?;
        let name = if pressed(one) { &one.name } else { word };
        Some((one.role, name.to_owned()))
    };
    let kinds = |all: &[RawElement]| all.iter().map(kind).collect::<Vec<_>>();
    let (had, has) = (kinds(was), kinds(now));
    let count = |all: &[_], one: &_| all.iter().filter(|other| *other == one).count();
    let around = now.iter().zip(&has).skip(1);
    let more = around
        .filter(|(_, kind)| kind.is_some() && count(&has, kind) > count(&had, kind))
        .map(|(one, _)| one);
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
