//! Each repeat of Enter or Space in a drive `key` line is judged as a press
//! of its own, once the app had time to answer the one before it.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use super::fixtures::{batch, run, session, tree_focused_on};
use super::rejudge_tests::{Moves, go, plain_next};
use crate::actions::{Key, NamedKey};
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::Received;
use crate::platform::{InputEvent, InputKey, RawElement};

#[test]
fn every_repeat_of_a_press_is_judged_on_what_the_one_before_it_reached() {
    for line in [
        "key enter*2",
        "key space*3",
        "key shift+enter*2",
        "key a enter*2",
    ] {
        // The first press is on a plain button, and leads to this one.
        let mut screen = Moves::to(tree_focused_on("Send"));
        let stop = run(Mode::Drive, &mut screen, line).stopped.expect(line);
        assert_eq!(stop.error.code, ErrorCode::NeedsConfirm, "{line}");
        assert_eq!(screen.fake.asked().len(), 1, "{line}");
        let downs = |key: NamedKey| {
            let down = Received::Input(InputEvent::KeyDown(InputKey::Key(Key::Named(key))));
            screen
                .fake
                .received()
                .iter()
                .filter(|one| **one == down)
                .count()
        };
        let pressed = downs(NamedKey::Enter) + downs(NamedKey::Space);
        assert_eq!(pressed, 1, "{line}: only the first went");
    }
    // Between plain ones all of them go, and nobody is asked.
    let mut screen = Moves::to(tree_focused_on("Save draft"));
    assert_eq!(go(&mut screen, "key enter*3"), None);
    assert!(screen.fake.asked().is_empty());
    assert_eq!(screen.fake.received().len(), 6);
}

#[test]
fn a_stop_between_repeats_counts_every_press_that_went() {
    let mut screen = Moves::to(tree_focused_on("Send"));
    let stop = run(Mode::Drive, &mut screen, "key tab*3 enter*2").stopped;
    let said = stop.expect("Send is asked about").error.message;
    assert!(
        said.contains("the first 3 of the 5 presses were posted, and then: "),
        "{said}"
    );
}

/// How long `line` waits, with the keyboard on `next` after its first press.
fn waited(next: RawElement, line: &str) -> Duration {
    waited_on(&mut Moves::to(next), line)
}

pub(super) fn waited_on(screen: &mut Moves, line: &str) -> Duration {
    let slept = Rc::new(Cell::new(Duration::ZERO));
    let more = Rc::clone(&slept);
    let pause = move |time| more.set(more.get() + time);
    let mut session = session(Mode::Drive).with_pause(pause);
    let (number, _) = session.observe(screen).unwrap();
    let before = slept.get();
    let ran = session.run(screen, number, &batch(line)).unwrap();
    assert_eq!(ran.stopped, None, "{line}");
    slept.get() - before
}

#[test]
fn an_app_gets_time_to_answer_each_press_before_the_next() {
    let one = Duration::from_millis(300);
    let button = || tree_focused_on("Save draft");
    assert_eq!(waited(button(), "key tab enter"), Duration::ZERO);
    assert_eq!(waited(button(), "key tab*9"), Duration::ZERO);
    assert_eq!(waited(button(), "key enter enter"), one);
    assert_eq!(waited(button(), "key shift+space*4"), one * 3);
    // In a text too: a form can ask one thing after another in one field.
    assert_eq!(waited(plain_next(), "key enter*9"), one * 8);
}

#[test]
fn a_field_that_stayed_the_same_for_a_while_can_still_lead_to_a_button() {
    let mut screen = Moves::to(tree_focused_on("Send"));
    screen.steps = vec![plain_next(); 4];
    let stop = run(Mode::Drive, &mut screen, "key enter*9").stopped;
    let said = stop.expect("Send is asked about").error.message;
    assert!(
        said.contains("the first 5 of the 9 presses were posted, and then: "),
        "{said}"
    );
}
