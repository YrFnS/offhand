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
use crate::perception::{Bounds, Role};
use crate::platform::fake::Received;
use crate::platform::{InputEvent, InputKey, RawElement};

/// A field or a document at `at` across, or with no place, that has the
/// keyboard.
fn on(role: Role, at: Option<i32>) -> RawElement {
    let mut root = plain_next();
    let field = root.children.last_mut().unwrap();
    field.role = role;
    field.bounds = at.map(|x| Bounds {
        x,
        y: 10,
        width: 100,
        height: 20,
    });
    root
}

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
    assert!(said.contains("3 of 5 presses were posted"), "{said}");
}

/// How long `line` waits, with the keyboard on `next` after its first press.
fn waited(next: RawElement, line: &str) -> Duration {
    waited_on(Moves::to(next), line)
}

fn waited_on(mut screen: Moves, line: &str) -> Duration {
    let slept = Rc::new(Cell::new(Duration::ZERO));
    let more = Rc::clone(&slept);
    let pause = move |time| more.set(more.get() + time);
    let mut session = session(Mode::Drive).with_pause(pause);
    let (number, _) = session.observe(&mut screen).unwrap();
    let before = slept.get();
    let ran = session.run(&mut screen, number, &batch(line)).unwrap();
    assert_eq!(ran.stopped, None, "{line}");
    slept.get() - before
}

#[test]
fn an_app_gets_time_to_answer_a_press_before_the_next_and_one_field_only_twice() {
    let one = Duration::from_millis(300);
    let button = || tree_focused_on("Save draft");
    assert_eq!(waited(button(), "key tab enter"), Duration::ZERO);
    assert_eq!(waited(button(), "key enter enter"), one);
    assert_eq!(waited(button(), "key enter*4"), one * 3);
    // Two looks tell that a press left the keyboard in one field.
    let field = || on(Role::TextField, Some(0));
    for line in [
        "key enter*3",
        "key enter*9",
        "key space*9",
        "key shift+enter*9",
    ] {
        assert_eq!(waited(field(), line), one * 2, "{line}");
    }
    // Each run of repeats is looked at, whatever the one before it found.
    assert_eq!(waited(field(), "key enter*9 tab enter*9"), one * 4);
    assert_eq!(waited(field(), "key enter*9 a enter*9"), one * 5);
    // A page can go on at any press, and so can what has no place to know it by.
    assert_eq!(waited(on(Role::Document, Some(0)), "key enter*5"), one * 4);
    assert_eq!(waited(on(Role::TextField, None), "key enter*5"), one * 4);
}

#[test]
fn a_field_that_stayed_the_same_for_a_while_can_still_lead_to_a_button() {
    // A form that asks one thing after another in the same field.
    let mut screen = Moves::to(tree_focused_on("Send"));
    screen.steps = vec![on(Role::TextField, Some(0)); 4];
    let stop = run(Mode::Drive, &mut screen, "key enter*9").stopped;
    let said = stop.expect("Send is asked about").error.message;
    assert!(said.contains("5 of 9 presses were posted"), "{said}");
}

#[test]
fn a_field_is_the_same_by_its_name_and_its_place_and_may_grow() {
    let field = |name: &str, x, y, height| {
        let mut root = on(Role::TextField, Some(x));
        let field = root.children.last_mut().unwrap();
        field.name = name.to_owned();
        let bounds = field.bounds.as_mut().unwrap();
        (bounds.y, bounds.height) = (y, height);
        root
    };
    let first = || field("Notes", 0, 100, 20);
    let pause = Duration::from_millis(300);
    let cases = [
        (first(), 2),
        (field("Notes", 0, 100, 40), 2),
        (field("Notes", 0, 80, 40), 2),
        (field("City", 0, 100, 20), 3),
        (field("Notes", 5, 100, 20), 3),
        (field("Notes", 0, 130, 20), 3),
    ];
    for (at, (second, waits)) in cases.into_iter().enumerate() {
        // The first press leaves the keyboard on one, the next on the other.
        let mut screen = Moves::to(second);
        screen.steps = vec![first()];
        let line = "key enter*4";
        assert_eq!(waited_on(screen, line), pause * waits, "case {at}");
    }
}

#[test]
fn a_field_that_cannot_be_read_for_a_moment_is_looked_at_once_more() {
    let pause = Duration::from_millis(300);
    let field = |unread_after| {
        let mut screen = Moves::to(on(Role::TextField, Some(0)));
        screen.unread_after = unread_after;
        screen
    };
    // The look before the line, two with a wait, and then one that fails.
    assert_eq!(waited_on(field(3), "key enter*6"), pause * 3);
    // One that had its wait is not given another.
    let stop = run(Mode::Drive, &mut field(2), "key enter*6").stopped;
    assert_eq!(stop.unwrap().error.code, ErrorCode::Unsupported);
}
