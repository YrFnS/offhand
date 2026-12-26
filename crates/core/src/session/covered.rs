//! What is at a point where the snapshot lists a control with a risk word.
//!
//! A browser answers at once with a guess and asks the page meanwhile. The
//! guess can be what a button covers, and while the page is busy it is said
//! again and again, so a platform that waits for an answer to stay the same
//! can still be given it. On an Edge whose page was busy for 150 ms of every
//! 170 the guess was relied on 3 times of 6. The snapshot tells where that
//! would matter: there the platform is asked more often before an answer that
//! lets the press through is believed. Every other point costs one question.
//!
//! What is not promised: a page that is busy for longer than all the asking
//! is still taken at its guess, and so is one with a control that came or
//! moved there after the snapshot, or that does not say it takes a
//! press. The second press of a double click has no time for more than one
//! question.

use crate::perception::{Element, Role, Snapshot};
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
        takes_a_press(one)
            && one.bounds.is_some_and(|place| place.holds(at.0, at.1))
            && rules.risky_word(&one.name).is_some()
            && Some(one.name.as_str()) != judged
    })
}

/// Whether a press on `one` acts on it. What only holds others is left out:
/// the title of a page or a dialog would make each point in it a slow one.
const fn takes_a_press(one: &Element) -> bool {
    match one.role {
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
        | Role::Other => one.capabilities.press,
        Role::List | Role::Table | Role::Menu | Role::Window | Role::Dialog | Role::Document => {
            false
        }
    }
}

/// What the platform says is at the screen point `at`. None too when it
/// cannot say. Where another control with a risk word is `listed` there
/// (`risky_at`), it is asked again as long as it says nothing, something harmless, or
/// what was `judged`.
pub(super) fn element_at(
    platform: &mut dyn Platform,
    window: WindowHandle,
    at: (i32, i32),
    judged: Option<&str>,
    (listed, rules): (bool, &RiskRules),
) -> Option<RawElement> {
    let mut ask = || platform.element_at(window, at.0, at.1).ok().flatten();
    let mut there = ask();
    let passes = |there: &RawElement| {
        Some(there.name.as_str()) == judged || rules.risky_word(&there.name).is_none()
    };
    for _ in 0..AGAIN {
        if !listed || !there.as_ref().is_none_or(passes) {
            break;
        }
        there = ask();
    }
    there
}
