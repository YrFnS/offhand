//! What a drive line that ended part way says of what it had posted.

use std::cell::Cell;
use std::time::Duration;

use super::fill_tests::{Screen, page};
use super::fixtures::{batch, fake, fake_with, session, tree, tree_focused_on};
use super::midway_tests::stop_after;
use super::pause_tests::{PAUSED, grace, observed};
use super::rejudge_tests::Moves;
use super::stop_key_tests::{STOPPED, is_cut_at, is_stopped_at, moments, quiet, watching};
use super::{HALTED, Side, Way};
use crate::config::Drive;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::Answer;

pub(super) const BEGUN: &str = "the line was begun with real input and cut short";
/// What a drag says first that ended with its button down.
pub(super) const DRAG_CUT: &str = "the line was begun with real input and cut short after its \
                                   button was pressed, which was let go where the pointer had \
                                   come, and then: ";
/// What a drag says first that ended with its button down away from where
/// it began.
pub(super) const DRAG_BACK: &str = "the line was begun with real input and cut short after its \
                                    button was pressed: the pointer went back to where the drag \
                                    began, and the button was let go there, and then: ";

#[test]
fn the_persons_stop_says_how_much_of_the_line_was_posted() {
    for (events, line, said) in [
        (
            2,
            r#"type "hello""#,
            "the first 2 of the 5 characters were posted",
        ),
        // A line break of two characters is typed as one.
        (
            2,
            r#"type "a\r\nbc""#,
            "the first 2 of the 4 characters were posted",
        ),
        (4, "key tab*50", "the first 2 of the 50 presses were posted"),
        // The key is down, and is let go.
        (
            2,
            "key ctrl+a*3",
            "the first 1 of the 3 presses were posted",
        ),
        (
            4,
            "click #2 double",
            "the first 1 of the 2 clicks were posted",
        ),
    ] {
        let (result, _, _) = stop_after(events, line);
        is_cut_at(&result, 1, &format!("{said}, and then: "));
    }
    for (events, line, far) in [
        (1, "key ctrl+a", "before its first key was pressed"),
        (1, "click #2", "before a button was pressed"),
        (2, "click #2 ctrl", "before a button was pressed"),
        (2, "click #2", "after its button was pressed and let go"),
        (1, "drag #2 #6", "before a button was pressed"),
        (1, "scroll #6 down", "before the wheel turned"),
    ] {
        let (result, _, _) = stop_after(events, line);
        is_cut_at(&result, 1, &format!("{BEGUN} {far}, and then: "));
    }
    is_cut_at(&stop_after(2, "drag #2 #6").0, 1, DRAG_CUT);
}

#[test]
fn a_stop_before_the_first_event_and_one_before_the_line_say_nothing_was() {
    let (result, fake, _) = stop_after(0, r#"type "hello""#);
    is_stopped_at(&result, 1);
    assert!(fake.received().is_empty());
    // The line before it ran whole.
    let mut fake = fake_with(tree());
    let (mut session, number) = watching(Mode::Drive, &mut fake);
    quiet(&mut fake, 2 + 2);
    fake.press(&moments([0, 300]));
    let lines = batch("type \"ab\"\ntype \"cd\"");
    is_stopped_at(&session.run(&mut fake, number, &lines).unwrap(), 2);
}

/// Runs `lines` while the person's own input, seen after `looks` looks, may
/// pause the session, and gives the message it stopped with.
fn paused(mode: Mode, looks: usize, lines: &str) -> String {
    let mut fake = fake();
    let (mut session, number) = observed(mode, &mut fake, &grace(0));
    fake.person().acts_after(looks, Duration::ZERO);
    let result = session.run(&mut fake, number, &batch(lines)).unwrap();
    let error = result.stopped.expect("the batch stopped").error;
    assert_eq!(error.code, ErrorCode::Refused);
    // What tells a caller how a pause is lifted still finds it.
    assert!(session.paused() && session.held_by_pause(&error));
    if mode == Mode::Auto {
        assert_eq!(result.ways, [(1, Way::Begun)]);
    }
    error.message
}

#[test]
fn a_pause_says_it_too() {
    let said = "the first 3 of the 5 characters were posted, and then: ";
    let line = r#"type "hello""#;
    assert_eq!(paused(Mode::Drive, 2 + 3, line), format!("{said}{PAUSED}"));
    let auto = paused(Mode::Auto, 2 + 3, line);
    assert!(auto.starts_with(&format!("{said}input that offhand did not post")));
}

#[test]
fn a_stop_that_began_as_a_pause_says_it_too() {
    // The first press of the stop key is seen as the person's own input, and
    // the second makes it a stop.
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(0));
    fake.person().acts_after(2 + 2, Duration::ZERO);
    quiet(&mut fake, 2 + 3);
    fake.press(&moments([0, 300]));
    let lines = batch(r#"type "hello""#);
    let result = session.run(&mut fake, number, &lines).unwrap();
    is_cut_at(
        &result,
        1,
        "the first 2 of the 5 characters were posted, and then: ",
    );
}

#[test]
fn the_callers_own_stop_says_it_too() {
    let [other, side] = Side::pair();
    let slept = Cell::new(0);
    let speed = Drive {
        pointer_speed: 100,
        ..Drive::default()
    };
    // The caller stops it on the pointer's way.
    let one = session(Mode::Drive).with_person(&speed);
    let mut session = one.with_side(side).with_pause(move |_| {
        slept.set(slept.get() + 1);
        if slept.get() == 3 {
            other.halt();
        }
    });
    let mut fake = fake();
    let (number, _) = session.observe(&mut fake).unwrap();
    // The first move is a jump: nothing says where the pointer is.
    let lines = batch("move #2\nmove #3");
    let result = session.run(&mut fake, number, &lines).unwrap();
    let stop = result.stopped.expect("the batch stopped");
    let said = format!("{BEGUN} on the pointer's way, and then: {HALTED}");
    assert_eq!((stop.line, stop.error.message), (2, said));
}

#[test]
fn nothing_is_counted_of_a_secret_field() {
    let said =
        format!("{BEGUN}, and how much was posted is not told of a secret field, and then: ");
    for line in [r#"type "hunter2""#, "key h u n t e r"] {
        let mut fake = fake_with(tree_focused_on("Password"));
        fake.answer(Answer::Yes);
        let (mut session, number) = watching(Mode::Drive, &mut fake);
        quiet(&mut fake, 2 + 4);
        fake.press(&moments([0, 300]));
        let result = session.run(&mut fake, number, &batch(line)).unwrap();
        assert!(!fake.received().is_empty());
        is_cut_at(&result, 1, &said);
    }
    // Nor of a line that a tab took to one.
    let mut screen = Moves::to(tree_focused_on("Password"));
    screen.fake.answer(Answer::Yes);
    let mut session = session(Mode::Drive);
    let number = session.observe(&mut screen).unwrap().0;
    // It goes on once the person said yes to the rest, for two characters.
    quiet(&mut screen.fake, 2 + 4 + 2);
    screen.fake.press(&moments([0, 300]));
    let lines = batch(r#"type "sam\thunter2""#);
    let result = session.run(&mut screen, number, &lines).unwrap();
    is_cut_at(&result, 1, &said);
}

#[test]
fn a_field_that_only_the_keyboard_sets_is_counted_as_one_line() {
    let stopped = |looks: usize, name: &str| {
        let mut screen = Screen::new(page(name, "Cc"));
        screen.fake.answer(Answer::Yes);
        let mut session = session(Mode::Drive);
        let number = session.observe(&mut screen).unwrap().0;
        quiet(&mut screen.fake, looks);
        screen.fake.press(&moments([0, 300]));
        let lines = batch(r#"set #4 "Samuel""#);
        let result = session.run(&mut screen, number, &lines).unwrap();
        let error = result.stopped?.error;
        assert!(error.message.ends_with(STOPPED), "{error}");
        Some((screen.posted, error.message.replace(STOPPED, "")))
    };
    // Four events select what is there, and one is each character.
    let mut most = 0;
    for looks in 2.. {
        let Some((posted, said)) = stopped(looks, "To") else {
            break;
        };
        let count = posted.saturating_sub(4);
        let told = match (posted, count) {
            (0, _) => String::new(),
            (_, 0) => format!(
                "{BEGUN} before any of its text, with the old text selected or gone, and then: "
            ),
            (_, count) => {
                format!("the first {count} of the 6 characters were posted, and then: ")
            }
        };
        assert_eq!(said, told, "{looks} looks");
        most = most.max(count);
    }
    // The last ends the line once the field shows it.
    assert_eq!(most, 5);
    for looks in 2..20 {
        let (posted, said) = stopped(looks, "Card number").expect("it takes longer");
        assert_eq!(said.is_empty(), posted == 0, "{said}");
        assert!(!said.contains(char::is_numeric), "{said}");
    }
}
