//! A line the safety gate stops runs only when the person at the machine
//! says yes: that line, that once, on the element they were shown.

use std::time::{Duration, Instant};

use super::fixtures::{
    batch, fail_after_the_stop_key, fake, fake_with, handle, run, run_after_change, session,
    session_with, show, stop_code, tree, tree_focused_on, tree_with,
};
use crate::actions::Key;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Bounds;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, Platform, RawElement, Window, WindowHandle,
};

const ACTING: [Mode; 3] = [Mode::Background, Mode::Auto, Mode::Drive];
/// What every `needs_confirm` after a question tells the caller to do.
const WHAT_TO_DO: &str = " Tell the person, and do not try to reach the same end another way.";
const SEND: &str = "\"Send\" matches the risk word `send`";

fn press(id: u64) -> Received {
    Received::Action(handle(id), ElementAction::Press)
}

/// A fake with a person who says yes, and whose screen is `next` from the
/// moment they have answered.
pub(super) struct Changing {
    pub fake: FakePlatform,
    pub next: Option<RawElement>,
}

impl Changing {
    fn to(next: RawElement) -> Self {
        let mut fake = fake();
        fake.answer(Answer::Yes);
        Self {
            fake,
            next: Some(next),
        }
    }
}

impl Platform for Changing {
    crate::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.fake.windows()
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.fake.snapshot(window)
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.fake.focused(window)
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        self.fake.element(element)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.fake.act(element, action)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.fake.input(event)
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        let answer = self.fake.confirm(question, wait)?;
        if let Some(next) = self.next.take() {
            show(&mut self.fake, next);
        }
        Ok(answer)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)
    }
}

#[test]
fn a_yes_runs_that_line_once_and_the_same_line_asks_again() {
    // One click reaches the platform: a press, or move, down and up.
    for (mode, one_click) in [(Mode::Background, 1), (Mode::Drive, 3)] {
        let mut fake = fake();
        fake.answer(Answer::Yes);
        let result = run(mode, &mut fake, "click #3\nclick #3\nclick #2");

        assert_eq!((result.done, result.dropped), (1, 1), "{mode:?}");
        let stop = result.stopped.unwrap();
        assert_eq!(
            (stop.line, stop.error.code),
            (2, ErrorCode::NeedsConfirm),
            "{mode:?}"
        );
        assert_eq!(fake.received().len(), one_click, "{mode:?}");
        let [first, second] = fake.asked() else {
            panic!("{mode:?}: each of the two lines asks");
        };
        assert_eq!(first, second);
    }

    let mut fake = fake();
    fake.answer(Answer::Yes);
    let result = run(Mode::Background, &mut fake, "click #3");
    assert_eq!((result.done, result.stopped), (1, None));
    assert_eq!(fake.received(), [press(3)]);
}

#[test]
fn a_yes_covers_no_other_line() {
    // The harmless line after it runs unasked; the risky one after that
    // would need a yes of its own.
    let mut fake = fake_with(tree_with("Save draft", |save| {
        save.name = "Delete draft".to_owned();
    }));
    fake.answer(Answer::Yes);
    let result = run(Mode::Background, &mut fake, "click #3\nfocus #4\nclick #2");

    assert_eq!(result.done, 2);
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm));
    let focus = Received::Action(handle(4), ElementAction::Focus);
    assert_eq!(fake.received(), [press(3), focus]);
    assert_eq!(fake.asked().len(), 2);
}

#[test]
fn a_no_and_no_answer_stop_the_batch_and_reach_nothing() {
    let said = [
        (Answer::No, "The person at the machine said no."),
        (
            Answer::TimedOut,
            "Nobody at the machine answered within 30000 ms.",
        ),
    ];
    for mode in ACTING {
        for (answer, how) in said {
            let mut fake = fake();
            fake.answer(answer);
            let result = run(mode, &mut fake, "click #3\nclick #2");

            assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}");
            let error = result.stopped.unwrap().error;
            assert_eq!(error.code, ErrorCode::NeedsConfirm, "{mode:?}");
            assert_eq!(
                error.message,
                format!("{how} The line was stopped for: {SEND}.{WHAT_TO_DO}"),
                "{mode:?}"
            );
            assert!(fake.received().is_empty(), "{mode:?}: {answer:?}");
            assert_eq!(fake.asked().len(), 1, "{mode:?}: {answer:?}");
        }
    }
}

#[test]
fn a_platform_that_fails_or_cannot_ask_stops_the_batch_and_reaches_nothing() {
    let failures = [
        (ErrorCode::Io, "the dialog broke", "the dialog broke"),
        (
            ErrorCode::Unsupported,
            "this OS shows no dialog",
            "this OS shows no dialog",
        ),
    ];
    for mode in ACTING {
        for (code, message, shown) in failures {
            // No snapshot and no element: after the look at the stop key,
            // the question is the first thing the line asks of the
            // platform, so that is the call that fails.
            let mut fake = fake();
            fake.answer(Answer::Yes);
            fail_after_the_stop_key(&mut fake, mode, Error::new(code, message));
            let lines = batch("confirm \"Go on?\"\nscroll down 2");
            let result = session(mode).run(&mut fake, 0, &lines).unwrap();

            assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}");
            let error = result.stopped.unwrap().error;
            assert_eq!(error.code, ErrorCode::NeedsConfirm, "{mode:?}");
            assert_eq!(
                error.message,
                format!(
                    "This line needs the yes of the person at the machine, and they could not \
                     be asked: {shown}. The line was stopped for: Go on?.{WHAT_TO_DO}"
                ),
            );
            assert!(fake.received().is_empty(), "{mode:?}: {code:?}");
            assert!(fake.asked().is_empty(), "the question was never shown");
        }
    }
}

#[test]
fn a_dry_run_asks_nobody() {
    for line in ["click #3", "key alt+f4", r#"confirm "Go on?""#] {
        let mut fake = fake();
        fake.answer(Answer::Yes);
        let result = run(Mode::DryRun, &mut fake, line);

        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm), "{line}");
        assert!(fake.asked().is_empty(), "{line}");
        assert!(fake.received().is_empty(), "{line}");
    }
    // It says why, and no more, as it did before anyone could be asked.
    let result = run(Mode::DryRun, &mut fake(), "click #3");
    assert_eq!(result.stopped.unwrap().error.message, SEND);
}

#[test]
fn a_confirm_line_goes_on_to_the_next_line_only_on_a_yes() {
    for mode in ACTING {
        let mut fake = fake();
        fake.answer(Answer::Yes);
        let result = run(mode, &mut fake, "confirm \"Archive?\"\nfocus #4");
        assert_eq!((result.done, result.stopped), (2, None), "{mode:?}");
        let focus = Received::Action(handle(4), ElementAction::Focus);
        assert_eq!(fake.received(), [focus], "{mode:?}");
        assert_eq!(fake.asked().len(), 1, "{mode:?}");

        let mut refusing = super::fixtures::fake();
        refusing.answer(Answer::No);
        let fake = &mut refusing;
        let result = run(mode, fake, "confirm \"Archive?\"\nfocus #4");
        assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}");
        assert_eq!(
            result.stopped.unwrap().error.message,
            "The person at the machine said no. The line was stopped for: Archive?. Tell the person, and do not try to reach the same end another way."
        );
        assert!(fake.received().is_empty(), "{mode:?}");
    }
}

#[test]
fn the_limits_and_the_fresh_reads_come_before_the_question() {
    // Over its limit, into a password field: stopped unasked.
    let mut fake = fake_with(tree_focused_on("Password"));
    let limits = Limits {
        type_chars: 3,
        ..Limits::default()
    };
    let lines = batch(r#"type "hunter2""#);
    let result = session_with(Mode::Drive, limits)
        .run(&mut fake, 0, &lines)
        .unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::InvalidCommand));
    assert!(fake.asked().is_empty());

    // "Send" is no longer what the snapshot listed: stale, and unasked.
    let renamed = tree_with("Send", |send| send.name = "Send all".to_owned());
    let (result, fake) = run_after_change(Mode::Background, renamed, "click #3");
    assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef));
    assert!(fake.asked().is_empty());

    // Focus is outside the window: refused, and unasked.
    let mut fake = fake_with(tree_focused_on(""));
    let result = run(Mode::Drive, &mut fake, "key alt+f4");
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert!(fake.asked().is_empty());
}

#[test]
fn the_disabled_and_capability_checks_come_after_a_yes() {
    let disabled_send = tree_with("Send", |send| send.state.enabled = false);
    let no_value = tree_with("Password", |field| field.capabilities.set_value = false);
    let no_press = tree_with("Send", |send| send.capabilities.press = false);
    for (tree, line, code) in [
        (disabled_send, "click #3", ErrorCode::Refused),
        (no_value, r#"set #8 "hunter2""#, ErrorCode::Unsupported),
        (no_press, "click #3", ErrorCode::NeedsDrive),
    ] {
        let mut fake = fake_with(tree);
        fake.answer(Answer::Yes);
        let result = run(Mode::Background, &mut fake, line);
        assert_eq!(stop_code(&result), Some(code), "{line}");
        assert_eq!(fake.asked().len(), 1, "{line}");
        assert!(fake.received().is_empty(), "{line}");
    }
}

/// Runs `line` with a person who says yes while the screen becomes `next`.
pub(super) fn run_as_the_screen_becomes(
    mode: Mode,
    next: RawElement,
    line: &str,
) -> (Option<Error>, Vec<Received>) {
    let mut screen = Changing::to(next);
    let result = run(mode, &mut screen, line);
    assert_eq!(screen.fake.asked().len(), 1, "{mode:?}: {line}");
    let error = result.stopped.map(|stop| stop.error);
    (error, screen.fake.received().to_vec())
}

#[test]
fn an_element_that_changed_between_the_yes_and_the_act_is_a_stale_ref() {
    let renamed = tree_with("Send", |send| send.name = "Send to all".to_owned());
    let another_role = tree_with("Send", |send| send.role = crate::perception::Role::Link);
    let mut gone = tree();
    gone.children.retain(|child| child.name != "Send");
    for mode in ACTING {
        for next in [&renamed, &another_role, &gone] {
            let (error, received) = run_as_the_screen_becomes(mode, next.clone(), "click #3");
            let error = error.expect("the line stops");
            assert_eq!(error.code, ErrorCode::StaleRef, "{mode:?}: {error}");
            assert!(received.is_empty(), "{mode:?}");
        }
    }
}

#[test]
fn keys_approved_for_one_focused_element_do_not_go_to_another() {
    // The person saw the "To" field; by their yes, focus is on a button.
    for line in ["key alt+f4", "key alt+f4 tab"] {
        let next = tree_focused_on("Save draft");
        let (error, received) = run_as_the_screen_becomes(Mode::Drive, next, line);
        let error = error.expect("the line stops");
        assert_eq!(error.code, ErrorCode::StaleRef, "{line}: {error}");
        assert!(
            error.message.contains("no longer the one the person"),
            "{error}"
        );
        assert!(received.is_empty(), "{line}");
    }

    // Focus left the window altogether: where the keys would go is unknown.
    let nowhere = tree_focused_on("");
    let (error, received) = run_as_the_screen_becomes(Mode::Drive, nowhere, "key alt+f4");
    assert_eq!(error.expect("the line stops").code, ErrorCode::Refused);
    assert!(received.is_empty());
}

#[test]
fn a_yes_for_one_field_does_not_reach_another_with_the_same_role_and_name() {
    // By their yes, focus is on a second field called "To", elsewhere.
    let mut twin = tree_focused_on("Save draft");
    for child in &mut twin.children {
        if child.name == "Save draft" {
            child.role = crate::perception::Role::TextField;
            child.name = "To".to_owned();
        }
    }
    let (error, received) = run_as_the_screen_becomes(Mode::Drive, twin, "key alt+f4");
    assert_eq!(error.expect("the line stops").code, ErrorCode::StaleRef);
    assert!(received.is_empty());
}

#[test]
fn a_yes_does_not_cover_an_element_that_became_a_password_field() {
    // The person was shown a plain field and a plain button.
    let secret = |name: &str| tree_with(name, |element| element.state.password = true);
    for (mode, next, line) in [
        (Mode::Drive, secret("To"), "key alt+f4"),
        (Mode::Background, secret("Send"), "click #3"),
    ] {
        let (error, received) = run_as_the_screen_becomes(mode, next, line);
        let error = error.expect("the line stops");
        assert_eq!(error.code, ErrorCode::StaleRef, "{line}: {error}");
        assert!(received.is_empty(), "{line}");
    }
}

#[test]
fn after_a_yes_the_line_acts_on_the_element_as_it_is_then() {
    // Disabled while the person was deciding.
    let disabled = tree_with("Send", |send| send.state.enabled = false);
    let (error, received) = run_as_the_screen_becomes(Mode::Background, disabled, "click #3");
    assert_eq!(error.expect("the line stops").code, ErrorCode::Refused);
    assert!(received.is_empty());

    // Moved while the person was deciding: the click lands where it is now.
    let moved = tree_with("Send", |send| {
        send.bounds = Some(Bounds {
            x: 500,
            y: 400,
            width: 80,
            height: 20,
        });
    });
    let (error, received) = run_as_the_screen_becomes(Mode::Drive, moved, "click #3");
    assert_eq!(error, None);
    let pointer = InputEvent::PointerMove { x: 540, y: 410 };
    assert_eq!(received.first(), Some(&Received::Input(pointer)));

    // Unchanged: it runs.
    let (error, received) = run_as_the_screen_becomes(Mode::Background, tree(), "click #3");
    assert_eq!(error, None);
    assert_eq!(received, [press(3)]);
}
