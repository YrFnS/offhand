//! A yes to a button that sends can last, for that button and no other.

use super::fixtures::{WINDOW, batch, fake, fake_with, session, show, stop_code, tree_with};
use super::{BatchResult, Session};
use crate::config::Safety;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::Answer;
use crate::platform::fake::FakePlatform;

fn lasting(minutes: u32) -> Session {
    let safety = Safety {
        send_minutes: minutes,
        ..Safety::default()
    };
    session(Mode::Background).with_confirmation(&safety)
}

fn run(session: &mut Session, fake: &mut FakePlatform, line: &str) -> BatchResult {
    let (number, _) = session.observe(fake).unwrap();
    session.run(fake, number, &batch(line)).unwrap()
}

/// A session whose person said yes to two presses of Send, and then `last`
/// to whether it may be pressed unasked.
fn after(last: Answer) -> (Session, FakePlatform) {
    let mut fake = fake();
    let mut session = lasting(30);
    fake.answer(Answer::Yes);
    assert_eq!(stop_code(&run(&mut session, &mut fake, "click #3")), None);
    assert_eq!(fake.asked().len(), 1, "one send puts one question");
    fake.answer(Answer::Yes);
    fake.answer(last);
    assert_eq!(stop_code(&run(&mut session, &mut fake, "click #3")), None);
    assert_eq!(fake.asked().len(), 3);
    (session, fake)
}

const REFUSED: Option<ErrorCode> = Some(ErrorCode::NeedsConfirm);

#[test]
fn a_yes_that_lasts_lets_the_same_button_be_pressed_unasked() {
    let (mut session, mut fake) = after(Answer::Yes);
    for _ in 0..3 {
        assert_eq!(stop_code(&run(&mut session, &mut fake, "click #3")), None);
    }
    assert_eq!(fake.asked().len(), 3, "nobody was asked again");
    assert_eq!(fake.received().len(), 5);
}

#[test]
fn a_no_or_silence_keeps_the_first_yes_and_is_not_asked_again() {
    for last in [Answer::No, Answer::TimedOut] {
        let (mut session, mut fake) = after(last);
        assert_eq!(fake.received().len(), 2, "the yes to the line stands");
        assert_eq!(
            stop_code(&run(&mut session, &mut fake, "click #3")),
            REFUSED
        );
        fake.answer(Answer::Yes);
        assert_eq!(stop_code(&run(&mut session, &mut fake, "click #3")), None);
        assert_eq!(fake.asked().len(), 5, "two lines, and no second offer");
    }
}

#[test]
fn the_question_says_what_it_covers_and_for_how_long() {
    let (_, fake) = after(Answer::Yes);
    assert_eq!(
        fake.asked()[2].0,
        "You allowed this press of the button below. May the AI agent press it again for the \
         next 30 minutes without asking you?\n\
         No answer within 30 s means no, and you are then asked each time.\n\n\
         offhand cannot see what is sent, or to whom. Say no in a window that can send money. \
         It counts for every button of this name in this window, until the agent's session ends. \
         Paying and deleting still ask each time.\n\n\
         Element: button \"Send\""
    );
}

#[test]
fn it_covers_no_other_name_and_no_other_session() {
    let (mut session, mut fake) = after(Answer::Yes);
    show(
        &mut fake,
        tree_with("Send", |send| send.name = "Send to all".to_owned()),
    );
    assert_eq!(
        stop_code(&run(&mut session, &mut fake, "click #3")),
        REFUSED
    );

    let (_, mut fake) = after(Answer::Yes);
    let other = run(&mut lasting(30), &mut fake, "click #3");
    assert_eq!(stop_code(&other), REFUSED);
}

/// A dialog that the window owns is another window, whatever its button is
/// called.
#[test]
fn it_covers_no_button_in_a_dialog_of_the_window() {
    let (mut session, mut fake) = after(Answer::Yes);
    show(
        &mut fake,
        tree_with("Send", |send| send.name = "Attach".to_owned()),
    );
    let mut dialog = super::owned_tests::dialog();
    dialog.children[1].name = "Send".to_owned();
    dialog.children[1].capabilities.press = true;
    fake.set_owned(WINDOW, super::owned_tests::dialog_window(), dialog);
    let ran = run(&mut session, &mut fake, "click \"Send\"");
    assert_eq!(stop_code(&ran), REFUSED);
}

/// Of two that read the same nobody can tell which one the yes was to.
#[test]
fn two_buttons_that_read_the_same_are_asked_about_each_time() {
    let (mut session, mut fake) = after(Answer::Yes);
    let twice = tree_with("Archive", |other| {
        other.name = "Send".to_owned();
        other.state.enabled = true;
    });
    fake.set_window(super::fixtures::window(), twice);
    let ran = run(&mut session, &mut fake, "click #3");
    assert_eq!(stop_code(&ran), REFUSED);
}

#[test]
fn a_window_with_the_handle_of_one_that_closed_is_asked_about() {
    let (mut session, mut fake) = after(Answer::Yes);
    fake.close(WINDOW);
    assert_eq!(session.let_go_of_closed(&mut fake), [WINDOW]);
    fake.set_window(super::fixtures::window(), super::fixtures::tree());
    let ran = run(&mut session, &mut fake, "click #3");
    assert_eq!(stop_code(&ran), REFUSED);
}

#[test]
fn a_window_that_was_let_go_of_and_taken_again_is_asked_about() {
    let (mut session, mut fake) = after(Answer::Yes);
    session.unbind();
    session.turn_to(&super::fixtures::window(), false).unwrap();
    let ran = run(&mut session, &mut fake, "click #3");
    assert_eq!(stop_code(&ran), REFUSED);
}

/// One page of these reads as every other.
#[test]
fn a_page_with_no_host_and_no_file_is_asked_about_each_time() {
    let handle = super::fixtures::handle(3);
    for address in ["about:blank", "data:text/html,a", "https:///a"] {
        let mut fake = fake();
        let mut session = lasting(30);
        for asked in 1..4 {
            fake.draw_in_a_page_at(handle, 1, address);
            fake.answer(Answer::Yes);
            let ran = run(&mut session, &mut fake, "click #3");
            assert_eq!(stop_code(&ran), None, "{address}");
            assert_eq!(fake.asked().len(), asked, "{address}");
        }
    }
}

#[test]
fn it_covers_no_page_of_another_site() {
    let handle = super::fixtures::handle(3);
    let mut fake = fake();
    fake.draw_in_a_page_at(handle, 1, "https://chat.example/a");
    (0..3).for_each(|_| fake.answer(Answer::Yes));
    let mut session = lasting(30);
    for _ in 0..2 {
        assert_eq!(stop_code(&run(&mut session, &mut fake, "click #3")), None);
    }
    assert!(
        fake.asked()[2].0.ends_with("Page: https://chat.example"),
        "the site is named"
    );
    fake.draw_in_a_page_at(handle, 1, "https://chat.example/b?c");
    assert_eq!(stop_code(&run(&mut session, &mut fake, "click #3")), None);
    fake.draw_in_a_page_at(handle, 1, "https://bank.example/a");
    assert_eq!(
        stop_code(&run(&mut session, &mut fake, "click #3")),
        REFUSED
    );
}

#[test]
fn a_page_that_does_not_say_where_it_is_is_asked_about_each_time() {
    let mut tree = super::fixtures::tree();
    let inside = std::mem::take(&mut tree.children);
    let mut page = super::fixtures::node(50, crate::perception::Role::Document, "Chat", None);
    page.children = inside;
    tree.children = vec![page];
    let mut fake = fake_with(tree);
    let mut session = lasting(30);
    for asked in 1..4 {
        fake.answer(Answer::Yes);
        let ran = run(&mut session, &mut fake, "click \"Send\"");
        assert_eq!(stop_code(&ran), None);
        assert_eq!(fake.asked().len(), asked);
    }
}

#[test]
fn a_button_that_does_more_than_send_is_never_offered() {
    for name in [
        "Send and delete",
        "Delete",
        "Submit",
        "Send payment",
        "Send 500 USD",
        "إرسال الدفع",
    ] {
        let mut fake = fake_with(tree_with("Send", |send| send.name = name.to_owned()));
        fake.answer(Answer::Yes);
        fake.answer(Answer::Yes);
        let safety = Safety::default();
        let mut session = Session::new(
            WINDOW,
            Mode::Background,
            crate::config::Config::default().risk_rules().unwrap(),
            crate::config::Limits::default(),
            crate::config::Actions::default(),
        )
        .with_pause(|_| {})
        .with_confirmation(&safety);
        for _ in 0..2 {
            assert_eq!(stop_code(&run(&mut session, &mut fake, "click #3")), None);
        }
        assert_eq!(fake.asked().len(), 2, "{name}");
    }
}

#[test]
fn a_time_of_none_never_offers_it() {
    let mut fake = fake();
    let mut session = lasting(0);
    for asked in 1..4 {
        fake.answer(Answer::Yes);
        assert_eq!(stop_code(&run(&mut session, &mut fake, "click #3")), None);
        assert_eq!(fake.asked().len(), asked);
    }
}

#[test]
fn it_ends_when_its_time_is_over() {
    use super::ask::Asking;
    use super::lasting::button;
    use std::time::{Duration, Instant};

    let mut fake = fake();
    fake.answer(Answer::Yes);
    let mut session = lasting(1);
    let (_, seen) = session.observe(&mut fake).unwrap();
    let seen = seen.clone();
    let send = seen.elements().iter().find(|one| one.id == 3).unwrap();
    let rules = super::fixtures::rules();
    let lines = batch("click #3");
    let spot = super::fresh::Spot {
        element: send.clone(),
        handle: super::fixtures::handle(3),
        window: None,
        risky_there: false,
        texts: Vec::new(),
    };
    let made = button(
        &mut fake,
        session.frame(),
        &lines[0],
        (Some(send), Some(&spot)),
        (Some(&seen), &rules),
    );
    let made = made.expect("Send may last");
    let asking = Asking::from_settings(&Safety {
        send_minutes: 1,
        ..Safety::default()
    });
    asking.offer(&mut fake, made.clone());
    assert!(
        !asking.lasts(&made, Instant::now()),
        "one yes is for one press"
    );
    asking.offer(&mut fake, made.clone());
    let now = Instant::now();
    assert!(asking.lasts(&made, now));
    assert!(!asking.lasts(&made, now + Duration::from_secs(61)));
}
