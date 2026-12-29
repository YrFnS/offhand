//! What is at a point where the snapshot lists a control with a risk word.
//!
//! A browser answers at once with a guess and asks the page meanwhile. The
//! guess can be what a button covers, and while the page is busy it is said
//! again and again, so a platform that waits for an answer to stay the same
//! can still be given it. On an Edge whose page was busy for 150 ms of every
//! 170 the guess was relied on 3 times of 6. The snapshot tells where that
//! would matter: there the platform is asked more often before an answer that
//! lets the press through is believed. Every other point costs one question
//! before a press.
//!
//! What is not promised: a page that is busy for longer than all the asking
//! is still taken at its guess, and so is one with a control that came or
//! moved there after the snapshot, or that does not say it takes a
//! press. The second press of a double click has no time for more than one
//! question.

use super::admit::{Holds, Step};
use super::own_mouse::{self, aim, lands_on};
use super::point::Place;
use crate::error::Error;
use crate::perception::{Capabilities, Role, Snapshot};
use crate::platform::{Platform, RawElement, WindowHandle};
use crate::safety::RiskRules;

/// How often a platform is asked again before such an answer is believed.
// Fixed: on Windows each question takes 225 ms or more of a browser, so these
// are about a second, and an app that knows at once answers in no time.
const AGAIN: usize = 4;

/// Whether the snapshot lists a control with a risk word at the screen point
/// `at`, other than one of the name that was `judged`. The snapshot does not
/// say which of two is on top.
pub(super) fn risky_at(
    snapshot: Option<&Snapshot>,
    rules: &RiskRules,
    at: (i32, i32),
    judged: Option<&str>,
) -> bool {
    let elements = snapshot.map_or(&[][..], Snapshot::elements);
    elements.iter().any(|one| {
        takes_a_press(one.role, one.capabilities)
            && one.bounds.is_some_and(|place| place.holds(at.0, at.1))
            && rules.risky_word(&one.name).is_some()
            && Some(one.name.as_str()) != judged
    })
}

/// Whether a press on an element acts on it. What only holds others is left out:
/// the title of a page or a dialog would make each point in it a slow one.
const fn takes_a_press(role: Role, can: Capabilities) -> bool {
    match role {
        Role::Button
        | Role::Link
        | Role::CheckBox
        | Role::RadioButton
        | Role::MenuItem
        | Role::Tab => true,
        Role::TextField
        | Role::ComboBox
        | Role::ListItem
        | Role::TreeItem
        | Role::Slider
        | Role::Heading
        | Role::Text
        | Role::Image
        | Role::Group
        | Role::Other => can.press,
        Role::List | Role::Table | Role::Menu | Role::Window | Role::Dialog | Role::Document => {
            false
        }
    }
}

/// Whether an element inside another is only a part of it, which a press goes
/// through: the text of a row, or a cell that is chosen with its row.
pub(super) const fn is_part(role: Role, can: Capabilities) -> bool {
    let held = matches!(
        role,
        Role::Text | Role::Heading | Role::Image | Role::Group | Role::ListItem | Role::Other
    );
    held && (!can.press || can.select)
}

/// The names with a risk word of the parts that the snapshot lists in `id` at
/// `at` (`is_part`), without those of a button, a link or the like in it. What
/// can be chosen is a part of a row alone: in a list it is an item of its own.
pub(super) fn texts_in(
    snapshot: Option<&Snapshot>,
    rules: &RiskRules,
    at: (i32, i32),
    id: u32,
) -> Vec<String> {
    let elements = snapshot.map_or(&[][..], Snapshot::elements);
    let mut from = elements.iter().skip_while(|one| one.id != id);
    let Some(whole) = from.next() else {
        return Vec::new();
    };
    let depth = whole.depth;
    let row = matches!(whole.role, Role::ListItem | Role::TreeItem) || whole.capabilities.select;
    // How deep the control is that the elements at hand are in.
    let mut control = None;
    from.take_while(|one| one.depth > depth)
        .filter(|one| {
            if control.is_some_and(|control| one.depth > control) {
                return false;
            }
            let can = one.capabilities;
            let part = is_part(one.role, can) && (row || !can.press);
            let acts = !part && takes_a_press(one.role, one.capabilities);
            control = acts.then_some(one.depth);
            let here = one.bounds.is_some_and(|place| place.holds(at.0, at.1));
            part && here && rules.risky_word(&one.name).is_some()
        })
        .map(|one| one.name.clone())
        .collect()
}

/// What `ask` answers, asked again while it `passes` where another control
/// with a risk word is `listed` (`risky_at`).
fn asked<T>(listed: bool, passes: impl Fn(&T) -> bool, mut ask: impl FnMut() -> T) -> T {
    let mut there = ask();
    for _ in 0..AGAIN {
        if !listed || !passes(&there) {
            break;
        }
        there = ask();
    }
    there
}

/// What the platform says is at the screen point `at`, asked again as long as
/// it says nothing, or something that `passes`, where another control with a
/// risk word is `listed` there. None when it cannot say, and there also for
/// what has no name: it can be the picture on that control.
pub(super) fn element_at(
    platform: &mut dyn Platform,
    window: WindowHandle,
    at: (i32, i32),
    listed: bool,
    passes: impl Fn(&RawElement) -> bool,
) -> Option<RawElement> {
    let ask = || platform.element_at(window, at.0, at.1).ok().flatten();
    let there = asked(listed, |there| there.as_ref().is_none_or(&passes), ask);
    there.filter(|there| !listed || !there.name.is_empty())
}

/// `refused` when the real mouse button of `step` would act on an element
/// with a risk word that is not the one the gate judged. Asked right before
/// the button goes down, with the pointer there: a page can show a button
/// where the pointer is. The end of a drag is judged with its start, so that
/// no button goes down for a drag that may not end there, and once more
/// before the button comes up (`drag::lands`). `holds` says that a line
/// before left a button down, which the pointer takes along.
///
/// Where the platform names nothing at the point the press goes out, unless
/// the snapshot lists another control with a risk word there: many an app
/// does not say, and `front` has seen that the window shows there.
pub(super) fn real_press(
    platform: &mut dyn Platform,
    window: WindowHandle,
    step: &Step<'_>,
    (holds, rules): (bool, &RiskRules),
) -> Result<(), Error> {
    let places = match step {
        Step::Click { on, .. } | Step::Hold(Holds::Mouse { on, .. }) => [Some(on), None],
        Step::Drag { from, to } => [Some(from), Some(to)],
        Step::Move { to } if holds => [Some(to), None],
        Step::Move { .. }
        | Step::Hold(_)
        | Step::Release(_)
        | Step::Scroll { .. }
        | Step::Type { .. }
        | Step::Key { .. }
        | Step::Act { .. }
        | Step::SetByHand { .. }
        | Step::Check { .. }
        | Step::Already
        | Step::Window(_)
        | Step::Open(_)
        | Step::Close(_)
        | Step::Upload(_)
        | Step::Clipboard(_)
        | Step::Wait(_)
        | Step::Approved => [None, None],
    };
    let mut places = places.into_iter().flatten();
    places.try_for_each(|on| real_lands(platform, window, on, rules))
}

/// `real_press`, for the one place `on`.
pub(super) fn real_lands(
    platform: &mut dyn Platform,
    window: WindowHandle,
    on: &Place,
    rules: &RiskRules,
) -> Result<(), Error> {
    let (at, window) = aim(platform, Some(window), on)?;
    let listed = own_mouse::listed(on);
    let ask = || platform.said_at(window, at.0, at.1).unwrap_or_default();
    let said = asked(listed, |said| covers(on, said, rules).is_none(), ask);
    if let Some(over) = covers(on, &said, rules) {
        return lands_on(platform, window, on, (at, Some(over)), rules);
    }
    let named = said.first().is_some_and(|there| !there.name.is_empty());
    let known = named || said.iter().any(|one| names(on, one));
    // A menu that is open there is a window of its own.
    if known || !listed || matches!(platform.shows_at(window, at.0, at.1), Ok(false)) {
        return Ok(());
    }
    lands_on(platform, window, on, (at, None), rules)
}

/// Whether `one` has a name, and is what the gate judged.
fn names(on: &Place, one: &RawElement) -> bool {
    !one.name.is_empty() && own_mouse::is_judged(on, one)
}

/// Which of `said`, an element and what is around it, has a risk word and is
/// over what was judged: the element itself, or a button or a link that it is
/// a part of. What is around the judged one was there when it was judged. A
/// text in the judged one can be that of a button over it as well.
fn covers<'a>(on: &Place, said: &'a [RawElement], rules: &RiskRules) -> Option<&'a RawElement> {
    let itself = |one: &RawElement| match on {
        Place::Element(spot) => one.name == spot.element.name,
        Place::Point(..) => true,
    };
    let over = said
        .iter()
        .take_while(|one| !(names(on, one) && itself(one)));
    let mut risky = over.enumerate().filter(|(at, one)| {
        let acts = *at == 0 || takes_a_press(one.role, one.capabilities);
        acts && !names(on, one) && rules.risky_word(&one.name).is_some()
    });
    risky.next().map(|(_, one)| one)
}
