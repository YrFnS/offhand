//! What the person says and does in auto mode: the one question of
//! `drive.allow = "ask"`, their own mouse and keyboard, and the stop key.

use std::time::Duration;

use super::auto_tests::allow;
use super::cut_tests::DRAG_CUT;
use super::fixtures::{
    batch, fake, fake_with, handle, stop_code, tree, tree_focused_on, tree_with, window,
};
use super::pause_tests::{grace, observed};
use super::stop_key_tests::{is_cut_at, is_stopped_at, moments, quiet};
use super::{BatchResult, RealInput, Session, Way};
use crate::actions::{Button, Key};
use crate::config::{Allow, Drive};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{
    Answer, ElementAction, InputEvent, InputKey, Modifier, PersonWatch, RawElement, Window,
};

/// A click that background mode has no action for.
pub(super) const REAL: &str = "click #2 right";
const WHAT_TO_DO: &str = " Tell the person, and do not try to reach the same end another way.";
pub(super) const REAL_INPUT_PAUSED: &str = "Until the person says it may go on, the session posts no real \
                                 input, opens and brings forward no window, moves no keyboard \
                                 focus, and does nothing to its window while that is in front; any \
                                 other line still runs";
pub(super) const START: PersonWatch = PersonWatch::Start { moves: true };

/// The session's window shows `tree` from now on. It is in front, or
/// another window has the front and the keyboard.
pub(super) fn put(fake: &mut FakePlatform, in_front: bool, tree: RawElement) {
    let window = Window {
        focused: in_front,
        ..window()
    };
    fake.set_window(window, tree);
}

fn asking(fake: &mut FakePlatform) -> (Session, u64) {
    observed(Mode::Auto, fake, &allow(Allow::Ask))
}

pub(super) fn stopped(result: &BatchResult) -> &Error {
    &result.stopped.as_ref().expect("it stopped").error
}

/// Whether `question` is the one about the mouse and the keyboard, and not
/// the safety gate's.
fn is_for_real_input(question: &str) -> bool {
    question.starts_with("An AI agent asks to use your own mouse and keyboard")
}

#[test]
fn one_yes_holds_for_the_session_and_is_asked_for_when_real_input_is_first_needed() {
    let mut fake = fake();
    let (mut session, number) = asking(&mut fake);
    let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!(result.stopped, None);
    assert!(fake.asked().is_empty(), "a line behind asks for nothing");
    assert_eq!(session.real_input(), Some(&RealInput::Ask));

    fake.answer(Answer::Yes);
    let lines = format!("{REAL}\nkey tab\n{REAL}");
    for _ in 0..2 {
        let result = session.run(&mut fake, number, &batch(&lines)).unwrap();
        assert_eq!((result.done, result.stopped), (3, None));
    }
    assert_eq!(fake.asked().len(), 1);
    let (question, wait) = &fake.asked()[0];
    assert!(is_for_real_input(question), "{question}");
    // The same time as every question has.
    assert_eq!(*wait, Duration::from_millis(30_000));
    assert!(question.contains("No answer within 30 s means no."));
    assert_eq!(session.real_input(), Some(&RealInput::Yes));

    // It ends with the session: the next one asks again.
    let (mut next, number) = asking(&mut fake);
    let result = next.run(&mut fake, number, &batch(REAL)).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive));
    assert_eq!(fake.asked().len(), 2);
}

#[test]
fn whatever_is_no_yes_is_a_no_until_the_session_ends() {
    let cannot = "the person at the machine could not be asked whether it may: no display";
    for (answer, why) in [
        (Some(Answer::No), "the person at the machine said no to it"),
        (
            Some(Answer::TimedOut),
            "nobody at the machine answered whether it may, within 30000 ms",
        ),
        (None, cannot),
    ] {
        let mut fake = fake();
        let (mut session, number) = asking(&mut fake);
        match answer {
            Some(answer) => fake.answer(answer),
            // The look at the stop key goes through, and the reads of whether
            // the line could run: the question does not.
            None => fake.fail_after(1 + 4, Error::new(ErrorCode::Unsupported, "no display")),
        }
        // A yes that nobody asks for.
        fake.answer(Answer::Yes);
        let asked = usize::from(answer.is_some());
        for _ in 0..3 {
            let lines = batch("move #2\nclick #2");
            let result = session.run(&mut fake, number, &lines).unwrap();
            assert_eq!((result.done, result.dropped), (0, 1));
            let error = stopped(&result);
            assert_eq!(error.code, ErrorCode::NeedsDrive, "{why}");
            assert_eq!(
                error.message,
                format!(
                    "background mode cannot do this: `move` moves the pointer. Real input would \
                     do it, and {why}.{WHAT_TO_DO}"
                )
            );
            assert_eq!(fake.asked().len(), asked, "{why}: asked once");
        }
        assert_eq!(session.real_input().map(RealInput::word), Some("refused"));
        assert!(fake.received().is_empty());
        // What needs no real input still runs.
        let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
        assert_eq!((result.done, result.stopped), (1, None));
    }
}

#[test]
fn a_yes_to_real_input_is_no_yes_to_a_risky_line_and_the_other_way_round() {
    // Yes to the mouse, and nobody answers the question about the line.
    let mut fake = fake();
    let (mut session, number) = asking(&mut fake);
    fake.answer(Answer::Yes);
    let risky = batch("click #3 right");
    let result = session.run(&mut fake, number, &risky).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm));
    assert!(fake.received().is_empty());
    let asked: Vec<bool> = (fake.asked().iter())
        .map(|(question, _)| is_for_real_input(question))
        .collect();
    assert_eq!(asked, [true, false], "two questions, in this order");
    // The line's question comes again each time, and the other does not.
    fake.answer(Answer::Yes);
    let result = session.run(&mut fake, number, &risky).unwrap();
    assert_eq!(result.stopped, None);
    let result = session.run(&mut fake, number, &risky).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm));
    assert_eq!(fake.asked().len(), 4);
    assert!(!is_for_real_input(&fake.asked()[2].0) && !is_for_real_input(&fake.asked()[3].0));

    // Yes to a risky line that runs behind, and to a `confirm` line: the
    // first real input still asks, and here nobody answers.
    let mut fake = fake_with(super::fixtures::tree());
    let (mut session, number) = asking(&mut fake);
    fake.answer(Answer::Yes);
    fake.answer(Answer::Yes);
    let lines = batch("click #3\nconfirm \"May I use the mouse?\"\nclick #2 right");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!(
        (result.done, stop_code(&result)),
        (2, Some(ErrorCode::NeedsDrive))
    );
    assert_eq!(fake.asked().len(), 3);
    assert!(is_for_real_input(&fake.asked()[2].0));
    assert_eq!(
        fake.received(),
        [Received::Action(handle(3), ElementAction::Press)]
    );
}

#[test]
fn nobody_is_asked_about_a_line_that_could_not_run_with_their_yes() {
    // Another button has the place of #2 since the look at the window.
    let renamed = tree_with("Save draft", |save| save.name = "Delete".to_owned());
    let disabled = tree_with("Send", |send| send.state.enabled = false);
    for (in_front, now, line, code) in [
        (false, tree(), "window maximize", ErrorCode::Refused),
        (true, disabled, "click #3 right", ErrorCode::Refused),
        (false, tree(), "type \"x\"", ErrorCode::Refused),
        (false, tree(), REAL, ErrorCode::Refused),
        (true, renamed, REAL, ErrorCode::StaleRef),
        (true, tree(), "scroll down 2", ErrorCode::Refused),
    ] {
        let mut fake = fake();
        let (mut session, number) = asking(&mut fake);
        put(&mut fake, in_front, now);
        fake.answer(Answer::Yes);
        let result = session.run(&mut fake, number, &batch(line)).unwrap();
        assert_eq!(stop_code(&result), Some(code), "{line}");
        assert!(fake.asked().is_empty(), "{line}");
        assert_eq!(session.real_input(), Some(&RealInput::Ask), "{line}");
        assert!(result.ways.is_empty() && fake.received().is_empty());
    }
}

#[test]
fn the_question_for_real_input_holds_nothing_of_the_agents_or_the_screens() {
    let mut fake = fake_with(tree_focused_on("Password"));
    let (mut session, number) = asking(&mut fake);
    let result = session
        .run(&mut fake, number, &batch("type \"hunter2\""))
        .unwrap();
    let state = session.real_input().expect("an auto session").said();
    for said in [&fake.asked()[0].0, &stopped(&result).message, &state] {
        for text in ["hunter2", "Password", "Mail"] {
            assert!(!said.contains(text), "{said}");
        }
    }
}

#[test]
fn a_stop_pressed_at_the_question_is_what_the_line_answers() {
    let mut fake = fake();
    let (mut session, number) = asking(&mut fake);
    // The look before the line saw nothing; the one after the answer does.
    quiet(&mut fake, 1);
    fake.press(&moments([0, 100, 200]));
    fake.answer(Answer::Yes);
    let result = session.run(&mut fake, number, &batch(REAL)).unwrap();
    is_stopped_at(&result, 1);
    assert!(session.stopped() && fake.received().is_empty());
}

#[test]
fn the_persons_input_pauses_real_input_and_lets_go_of_what_is_held() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Auto, &mut fake, &grace(0));
    // The first line runs behind, where nobody watches. The second takes
    // looks before its checks and its first two events.
    fake.person().acts_after(1 + 1 + 2, Duration::ZERO);
    let lines = batch("click #2\nkey ctrl+a*3\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((result.done, result.dropped), (1, 1));
    // The line that was cut short had posted input, and is named for it.
    assert_eq!(result.ways, [(1, Way::Behind), (2, Way::Begun)]);
    let error = stopped(&result).clone();
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(error.message.ends_with(REAL_INPUT_PAUSED), "{error}");
    assert!(session.paused() && !session.stopped());
    assert!(session.held_by_pause(&error));
    let said = "the first 1 of the 3 presses were posted, and then: ";
    let error = error.message.strip_prefix(said).expect("what was posted");
    let (ctrl, a) = (
        InputKey::Modifier(Modifier::Ctrl),
        InputKey::Key(Key::Char('a')),
    );
    let ups_and_downs = [
        InputEvent::KeyDown(ctrl),
        InputEvent::KeyDown(a),
        InputEvent::KeyUp(a),
        InputEvent::KeyUp(ctrl),
    ];
    let behind = Received::Action(handle(2), ElementAction::Press);
    let mut received = vec![behind.clone()];
    received.extend(ups_and_downs.map(Received::Input));
    assert_eq!(fake.received(), received);

    // Paused: a line that acts on a window behind goes on, and one that
    // needs real input is refused with nobody asked and nothing watched.
    let watched = fake.person().asked().len();
    put(&mut fake, false, tree());
    let lines = batch("click #2\nclick #3 right");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((result.done, &*stopped(&result).message), (1, error));
    assert_eq!(result.ways, [(1, Way::Behind)], "nothing was posted");
    received.push(behind);
    assert_eq!(fake.received(), received);
    assert!(fake.asked().is_empty());
    assert!(!fake.person().asked()[watched..].contains(&START));

    // It is lifted as in drive mode, after a quiet time.
    session.resume(&mut fake).unwrap();
    assert!(!session.paused());
    put(&mut fake, true, tree());
    let result = session.run(&mut fake, number, &batch(REAL)).unwrap();
    assert_eq!(result.stopped, None);
}

#[test]
fn the_question_is_not_asked_while_the_session_is_paused() {
    let mut fake = fake();
    let drive = Drive {
        allow: Allow::Ask,
        ..grace(0)
    };
    let (mut session, number) = observed(Mode::Auto, &mut fake, &drive);
    fake.answer(Answer::Yes);
    fake.person().acts_after(1, Duration::ZERO);
    // One look finds that no watch runs, the next the person's hand.
    let result = session.run(&mut fake, number, &batch(REAL)).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert!(session.paused());
    let asked = fake.asked().len();
    let result = session.run(&mut fake, number, &batch(REAL)).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert_eq!(fake.asked().len(), asked, "nobody is asked while paused");
    assert!(fake.received().is_empty());
}

#[test]
fn only_the_first_line_of_a_session_has_the_grace_time() {
    for (first, pauses) in [("wait 5\n", true), ("", false)] {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Auto, &mut fake, &grace(300));
        fake.person().acts_after(0, Duration::from_millis(299));
        let lines = batch(&format!("{first}{REAL}"));
        let result = session.run(&mut fake, number, &lines).unwrap();
        assert_eq!(result.stopped.is_some(), pauses, "{first:?}");
    }
}

#[test]
fn the_stop_key_ends_both_ways_and_lets_the_button_go() {
    for (lines, looks, posted, said) in [
        // Behind: before the line, and when it has passed its checks.
        ("click #2", 1, Vec::new(), ""),
        // For real, with the button down.
        (
            "drag #2 #6",
            2 + 2,
            vec![
                InputEvent::ButtonDown(Button::Left),
                InputEvent::ButtonUp(Button::Left),
            ],
            DRAG_CUT,
        ),
    ] {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Auto, &mut fake, &Drive::default());
        quiet(&mut fake, looks);
        fake.press(&moments([0, 100, 200]));
        let result = session.run(&mut fake, number, &batch(lines)).unwrap();
        is_cut_at(&result, 1, said);
        let buttons: Vec<InputEvent> = (fake.received().iter())
            .map(|received| match received {
                Received::Input(event) => event.clone(),
                Received::Action(..) => panic!("{lines}: nothing acts behind"),
            })
            .filter(|event| !matches!(event, InputEvent::PointerMove { .. }))
            .collect();
        assert_eq!(buttons, posted, "{lines}");
        // Neither way runs again.
        for line in ["click #2", REAL] {
            let error = session.run(&mut fake, number, &batch(line)).unwrap_err();
            assert_eq!(error.code, ErrorCode::Refused);
            assert!(!session.held_by_pause(&error));
        }
    }
}
