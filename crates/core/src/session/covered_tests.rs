//! A control with a risk word over what a line names, in an app that says for
//! a while what is under it.

use super::fixtures::{batch, handle, show};
use super::own_input_tests::observed;
use super::own_mouse_tests::holding;
use super::point_fixtures::Desk;
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::{Answer, RawElement};

/// What stops `line`, to which the person says yes, where a button `inside`
/// covers the middle of "To", which is #4, or of "Send", which is #3, and the
/// app says `guesses` times that `over` is there; and how often it was asked.
fn covered(line: &str, (over, inside): (&str, &str), guesses: usize) -> (Option<ErrorCode>, usize) {
    let (id, role, middle) = match over {
        "To" => (4, Role::TextField, (200, 115)),
        _ => (3, Role::Button, (240, 210)),
    };
    let mut desk = Desk::new();
    show(&mut desk.fake, holding(over, inside, middle));
    desk.fake.answer(Answer::Yes);
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut desk.fake);
    desk.guesses = Some((guesses, RawElement::new(handle(id), role, over)));
    let ran = session.run(&mut desk, number, &batch(line)).unwrap();
    let stopped = ran.stopped.map(|stop| stop.error.code);
    assert_eq!(stopped.is_none(), !desk.fake.posted().is_empty(), "{line}");
    (stopped, desk.asked_at)
}

const TO: (&str, &str) = ("To", "Delete all");

#[test]
fn a_guess_is_not_believed_where_a_control_with_a_risk_word_is_listed() {
    for guesses in 0..=4 {
        for line in ["click #4 right", "click #4 double", "drag #2 #4"] {
            let (stopped, _) = covered(line, TO, guesses);
            assert_eq!(stopped, Some(ErrorCode::Refused), "{line}, {guesses}");
        }
    }
}

/// The guess can have a risk word of its own. The yes was to that one.
#[test]
fn a_yes_to_send_presses_no_button_that_covers_it() {
    for guesses in 1..=4 {
        for line in ["click #3 right", "click #3 double", "click 640,210 right"] {
            let (stopped, _) = covered(line, ("Send", "Delete all"), guesses);
            assert!(stopped.is_some(), "{line}, {guesses}");
        }
    }
}

/// A dialog can be over a "Delete all" of its page: the line runs in the end.
#[test]
fn an_answer_that_stays_is_believed_and_other_points_are_asked_about_once() {
    assert_eq!(covered("click #4 right", TO, 99), (None, 5));
    assert_eq!(covered("click 600,115 right", TO, 99), (None, 5));
    // The second press has no time for more than one question.
    assert_eq!(covered("click #4 double", TO, 99), (None, 6));
    assert_eq!(covered("click #4 right", ("To", "Apples"), 99), (None, 1));
    assert_eq!(
        covered("click 600,115 right", ("To", "Apples"), 99),
        (None, 1)
    );
    // The wheel presses nothing.
    assert_eq!(covered("scroll 600,115 down", TO, 99), (None, 1));
}

/// Nothing said is no answer either, and the person is told so.
#[test]
fn an_app_that_says_nothing_there_is_asked_again() {
    let mut desk = Desk::new();
    show(&mut desk.fake, holding("To", "Delete all", (200, 115)));
    desk.fake.answer(Answer::Yes);
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut desk.fake);
    desk.blind = true;
    let line = batch("click 600,115 right");
    assert!(
        session
            .run(&mut desk, number, &line)
            .unwrap()
            .stopped
            .is_none()
    );
    // At the gate, once more after the yes, and before the press.
    assert_eq!(desk.asked_at, 15);
}
