//! `check` and `uncheck` are done when the box reads as asked, and not
//! before.

use std::time::Duration;

use super::fixtures::{batch, fake_with, handle, session_with, stop_code, tree, tree_with, window};
use super::stop_key_tests::{is_stopped_at, moments, quiet};
use super::{BatchResult, Screen, Session};
use crate::config::{Drive, Limits};
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{ElementAction, RawElement};

const ACTING: [Mode; 3] = [Mode::Background, Mode::Auto, Mode::Drive];
/// `limits.change_pause_millis`, which is how long the session sleeps
/// between two looks at a box it toggled.
const PAUSE: Duration = Duration::from_millis(150);

/// "Save draft", #2, as a box that can be toggled. None is its third,
/// mixed state.
fn check_box(checked: Option<bool>) -> RawElement {
    tree_with("Save draft", |element| {
        element.capabilities.toggle = true;
        element.state.checked = checked;
    })
}

/// `check_box(checked)` with one more change made to the box.
fn box_with(checked: Option<bool>, change: fn(&mut RawElement)) -> RawElement {
    let mut tree = check_box(checked);
    let found = tree
        .children
        .iter_mut()
        .find(|child| child.handle == handle(2));
    change(found.expect("the fixture tree has #2"));
    tree
}

fn renamed(element: &mut RawElement) {
    // A risk word, which the gate would stop a line on.
    element.name = "Send".to_owned();
}

fn disabled(element: &mut RawElement) {
    element.state.enabled = false;
}

/// Runs `line` on a window that shows `first`, and then each of `then` in
/// turn, one for every pause the session sleeps through: a toggle shows a
/// moment after it was sent, as in an app that answers late.
fn run_on(
    mode: Mode,
    first: RawElement,
    then: Vec<RawElement>,
    line: &str,
) -> (BatchResult, FakePlatform) {
    let mut fake = fake_with(first);
    let mut session = session_with(mode, Limits::default()).with_pause(fake.sleeper());
    let number = session.observe(&mut fake).unwrap().0;
    for (tree, turn) in then.into_iter().zip(1..) {
        fake.set_window_after(PAUSE * turn, window(), tree);
    }
    let result = session.run(&mut fake, number, &batch(line)).unwrap();
    (result, fake)
}

/// The same, on a box that reads `first` and then as each of `then`.
fn run_on_box(
    mode: Mode,
    first: Option<bool>,
    then: &[Option<bool>],
    line: &str,
) -> (BatchResult, FakePlatform) {
    let then = then.iter().copied().map(check_box).collect();
    run_on(mode, check_box(first), then, line)
}

/// How many toggles the box was sent, which is all the platform was asked
/// to do.
fn toggles(fake: &FakePlatform) -> usize {
    let toggle = Received::Action(handle(2), ElementAction::Toggle);
    assert!(
        fake.received().iter().all(|received| *received == toggle),
        "{:?}",
        fake.received()
    );
    fake.received().len()
}

#[test]
fn one_toggle_is_enough_for_a_box_that_then_reads_as_asked() {
    for mode in ACTING {
        for (first, line) in [(false, "check #2"), (true, "uncheck #2")] {
            let (result, fake) = run_on_box(mode, Some(first), &[Some(!first)], line);
            assert_eq!((result.done, result.stopped), (1, None), "{line}");
            assert_eq!(toggles(&fake), 1, "{line}");
        }
    }
}

#[test]
fn a_box_with_a_third_state_is_toggled_again_until_it_reads_as_asked() {
    let (off, on, mixed) = (Some(false), Some(true), None);
    for mode in ACTING {
        // The box goes round: unchecked, checked, mixed.
        for (first, then, line, sent) in [
            (mixed, [off, on], "check #2", 2),
            (on, [mixed, off], "uncheck #2", 2),
            (mixed, [off, on], "uncheck #2", 1),
        ] {
            let (result, fake) = run_on_box(mode, first, &then, line);
            let case = format!("{mode:?}, {line} on {first:?}");
            assert_eq!((result.done, result.stopped), (1, None), "{case}");
            assert_eq!(toggles(&fake), sent, "{case}");
        }
    }
}

#[test]
fn a_box_that_a_toggle_does_not_change_fails_the_line_and_is_toggled_once() {
    for mode in ACTING {
        for (first, line, state) in [
            (Some(false), "check #2", "#2 is unchecked after 1 toggle"),
            (Some(true), "uncheck #2", "#2 is checked after 1 toggle"),
            (
                None,
                "check #2",
                "#2 is neither checked nor unchecked after 1 toggle",
            ),
        ] {
            let (result, fake) = run_on_box(mode, first, &[], line);
            let stop = result.stopped.expect("the line fails");
            assert_eq!(stop.error.code, ErrorCode::Unsupported, "{line}");
            assert!(stop.error.message.starts_with(state), "{stop:?}");
            assert_eq!((result.done, toggles(&fake)), (0, 1), "{line}");
            // It waited for the box as long as a batch waits for a change.
            assert_eq!(fake.slept(), PAUSE * 2, "{line}");
        }
    }
}

#[test]
fn a_box_that_two_toggles_do_not_bring_there_fails_the_line() {
    for mode in ACTING {
        // The first toggle leaves it mixed, and the second unchecks it.
        let then = [None, Some(false)];
        let (result, fake) = run_on_box(mode, Some(false), &then, "check #2");
        let stop = result.stopped.expect("the line fails");
        assert_eq!(stop.error.code, ErrorCode::Unsupported);
        let state = "#2 is unchecked after 2 toggles";
        assert!(stop.error.message.starts_with(state), "{stop:?}");
        assert_eq!((result.done, toggles(&fake)), (0, 2));
    }
}

#[test]
fn a_box_that_is_no_longer_what_the_checks_judged_gets_no_second_toggle() {
    let another_role: fn(&mut RawElement) = |element| element.role = Role::Link;
    let no_toggle: fn(&mut RawElement) = |element| element.capabilities.toggle = false;
    let stale = "#2 is no longer what the snapshot listed; observe again";
    for mode in ACTING {
        for (change, code, says) in [
            (renamed as fn(&mut RawElement), ErrorCode::StaleRef, stale),
            (another_role, ErrorCode::StaleRef, stale),
            (disabled, ErrorCode::Refused, "#2 is disabled"),
            (
                no_toggle,
                ErrorCode::Unsupported,
                "#2 offers no toggle action, so `check` cannot run on it",
            ),
        ] {
            // The first toggle leaves the box mixed, and a second would
            // check it.
            let then = vec![box_with(None, change), box_with(Some(true), change)];
            let (result, fake) = run_on(mode, check_box(Some(false)), then, "check #2");
            let stop = result.stopped.expect("the line fails");
            let message = format!("`check` sent #2 1 toggle and stopped there: {says}");
            assert_eq!((stop.error.code, stop.error.message), (code, message));
            assert_eq!((result.done, toggles(&fake)), (0, 1), "{mode:?}: {says}");
            assert!(fake.asked().is_empty(), "{mode:?}: {says}");
        }
    }
}

#[test]
fn a_box_that_reads_as_asked_is_done_only_while_it_is_the_box_the_line_names() {
    for mode in ACTING {
        let then = vec![box_with(Some(true), renamed)];
        let (result, fake) = run_on(mode, check_box(Some(false)), then, "check #2");
        assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef), "{mode:?}");
        assert_eq!((result.done, toggles(&fake)), (0, 1), "{mode:?}");

        // A box its own toggle disabled is checked all the same, which is
        // what the line asked for.
        let then = vec![box_with(Some(true), disabled)];
        let (result, fake) = run_on(mode, check_box(Some(false)), then, "check #2");
        assert_eq!((result.done, result.stopped), (1, None), "{mode:?}");
        assert_eq!(toggles(&fake), 1, "{mode:?}");
    }
}

#[test]
fn a_batch_that_stopped_at_a_line_that_toggled_does_not_say_nothing_was_to_change() {
    for mode in ACTING {
        // `check` finds the box checked. `uncheck` toggles it, and the box
        // never shows a change.
        let (result, fake) = run_on_box(mode, Some(true), &[], "check #2\nuncheck #2");
        assert_eq!((result.done, toggles(&fake)), (1, 1), "{mode:?}");
        assert_eq!(stop_code(&result), Some(ErrorCode::Unsupported));
        // As after any line that fails midway: it did not look.
        assert_eq!(result.screen, Screen::NotLooked, "{mode:?}");
    }
}

/// A session that has observed a mixed box two toggles away from checked:
/// it reads unchecked a pause after the first toggle, and checked a pause
/// after that. A person's own input counts from the first moment.
fn waiting_for_the_box(mode: Mode) -> (Session, u64, FakePlatform) {
    let mut fake = fake_with(check_box(None));
    let at_once = Drive {
        pause_grace_millis: 0,
        ..Drive::default()
    };
    let mut session = session_with(mode, Limits::default())
        .with_person(&at_once)
        .with_pause(fake.sleeper());
    let number = session.observe(&mut fake).unwrap().0;
    fake.set_window_after(PAUSE, window(), check_box(Some(false)));
    fake.set_window_after(PAUSE * 2, window(), check_box(Some(true)));
    (session, number, fake)
}

#[test]
fn the_persons_input_while_a_drive_line_waits_for_the_box_pauses_it() {
    let (mut session, number, mut fake) = waiting_for_the_box(Mode::Drive);
    // The line's two looks see nothing. The third is the first of the wait
    // for the box, 50 ms after the toggle.
    fake.person().acts_after(2, Duration::ZERO);
    let result = session.run(&mut fake, number, &batch("check #2")).unwrap();
    let stop = result.stopped.expect("the line is paused");
    assert_eq!(stop.error.code, ErrorCode::Refused);
    let paused = "The session is paused and runs no line";
    assert!(stop.error.message.contains(paused), "{stop:?}");
    assert!(session.paused() && !session.stopped());
    assert_eq!((result.done, toggles(&fake)), (0, 1), "no second toggle");
}

#[test]
fn the_stop_key_while_a_line_waits_for_the_box_stops_it() {
    for mode in ACTING {
        let (mut session, number, mut fake) = waiting_for_the_box(mode);
        // The line's two looks at the key see no press. The third is the
        // first of the wait for the box, 50 ms after the toggle.
        quiet(&mut fake, 2);
        fake.press(&moments([0, 300]));
        let result = session.run(&mut fake, number, &batch("check #2")).unwrap();
        is_stopped_at(&result, 1);
        assert!(session.stopped(), "{mode:?}");
        assert_eq!((result.done, toggles(&fake)), (0, 1), "{mode:?}");
    }
}

#[test]
fn a_box_that_cannot_be_read_back_fails_the_line() {
    for mode in ACTING {
        // The box is gone from the window a moment after the toggle.
        let mut gone = tree();
        gone.children.retain(|child| child.name != "Save draft");
        let (result, fake) = run_on(mode, check_box(Some(false)), vec![gone], "check #2");
        let stop = result.stopped.expect("the line fails");
        assert_eq!(stop.error.code, ErrorCode::StaleRef);
        let unread = "#2 could not be read back after 1 toggle";
        assert!(stop.error.message.starts_with(unread), "{stop:?}");
        assert_eq!((result.done, toggles(&fake)), (0, 1));
    }
}
