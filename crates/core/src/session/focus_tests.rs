//! `type` and `key` act on the element that holds keyboard focus, so the
//! session asks the platform which one that is just before the line runs.

use std::time::{Duration, Instant};

use super::fixtures::{
    MODES, batch, fail_after_the_stop_key, fake, fake_with, handle, run, run_after_change, session,
    show, stop_code, tree_focused_on, tree_with,
};
use crate::actions::{Key, NamedKey};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, InputKey, Platform, RawElement, Window,
    WindowHandle,
};

/// A fake whose screen changes when it is acted on: the first action or
/// input event that goes through puts `next` on the screen.
struct Shifting {
    fake: FakePlatform,
    next: Option<RawElement>,
}

impl Shifting {
    fn to(next: RawElement) -> Self {
        Self {
            fake: fake(),
            next: Some(next),
        }
    }

    fn shift(&mut self) {
        if let Some(next) = self.next.take() {
            show(&mut self.fake, next);
        }
    }
}

impl Platform for Shifting {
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
        self.fake.act(element, action)?;
        self.shift();
        Ok(())
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.fake.input(event)?;
        self.shift();
        Ok(())
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.fake.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)
    }
}

/// The modes in which a risky key waits for the person. Background mode
/// posts none on their desktop, and asks nobody.
const WAIT: [Mode; 3] = [Mode::DryRun, Mode::Auto, Mode::Drive];

fn focus_action(id: u64) -> Received {
    Received::Action(handle(id), ElementAction::Focus)
}

fn text(text: &str) -> Received {
    Received::Input(InputEvent::Text(text.to_owned()))
}

/// `tree()` with one more element, which holds the focus. No snapshot of
/// `tree()` lists it.
fn tree_with_a_new_focused(role: Role, name: &str, password: bool) -> RawElement {
    let mut root = tree_focused_on("");
    let mut new = RawElement::new(ElementHandle(900), role, name);
    new.state.focused = true;
    new.state.password = password;
    root.children.push(new);
    root
}

#[test]
fn typing_after_focusing_a_password_field_needs_approval() {
    for typed in ["hunter2", "x"] {
        // The focus action moves focus from #4 to the password field.
        let mut screen = Shifting::to(tree_focused_on("Password"));
        let lines = format!("focus #8\ntype \"{typed}\"");
        let result = run(Mode::Drive, &mut screen, &lines);

        assert_eq!(result.done, 1);
        let stop = result.stopped.unwrap();
        assert_eq!((stop.line, stop.error.code), (2, ErrorCode::NeedsConfirm));
        assert_eq!(
            screen.fake.received(),
            [focus_action(8)],
            "nothing is posted after the focus action"
        );
    }
}

#[test]
fn before_any_snapshot_the_platform_still_says_what_has_focus() {
    // Focus is on the "To" field: nothing stands in the way.
    let mut fake = fake();
    let lines = "type \"hi\"\nkey tab";
    let result = session(Mode::Drive)
        .run(&mut fake, 0, &batch(lines))
        .unwrap();
    assert_eq!((result.done, result.stopped), (2, None));
    assert_eq!(fake.received().first(), Some(&text("h")));

    for mode in WAIT {
        for (focus, line) in [("Password", r#"type "hunter2""#), ("Send", "key enter")] {
            let mut fake = fake_with(tree_focused_on(focus));
            let result = session(mode).run(&mut fake, 0, &batch(line)).unwrap();
            assert_eq!(
                stop_code(&result),
                Some(ErrorCode::NeedsConfirm),
                "{mode:?}: {line}"
            );
            assert!(fake.received().is_empty(), "{mode:?}: {line}");
        }
    }
}

#[test]
fn a_key_after_a_click_goes_where_focus_is_then() {
    // The click leaves focus on the "To" field, and Enter is harmless there.
    let mut fake = fake();
    let result = run(Mode::Drive, &mut fake, "click #2\nkey enter");
    assert_eq!((result.done, result.stopped), (2, None));
    // The click is move, down, up; the key is down, up.
    assert_eq!(fake.received().len(), 5);

    // The click moves focus to "Send", where Enter would send.
    for (mode, click_only, code) in [
        (Mode::Background, 1, ErrorCode::NeedsDrive),
        (Mode::Drive, 3, ErrorCode::NeedsConfirm),
    ] {
        let mut screen = Shifting::to(tree_focused_on("Send"));
        let result = run(mode, &mut screen, "click #2\nkey enter");

        assert_eq!(result.done, 1, "{mode:?}");
        let stop = result.stopped.unwrap();
        assert_eq!((stop.line, stop.error.code), (2, code), "{mode:?}");
        assert_eq!(screen.fake.received().len(), click_only, "{mode:?}");
    }
}

#[test]
fn focus_then_type_then_key_runs_to_the_end() {
    let lines = "focus #4\ntype \"a\"\nkey enter";
    let enter = InputKey::Key(Key::Named(NamedKey::Enter));

    let mut fake = fake();
    let result = run(Mode::Drive, &mut fake, lines);
    assert_eq!((result.done, result.stopped), (3, None));
    assert_eq!(
        fake.received(),
        [
            focus_action(4),
            text("a"),
            Received::Input(InputEvent::KeyDown(enter)),
            Received::Input(InputEvent::KeyUp(enter)),
        ]
    );

    let result = run(Mode::DryRun, &mut fake, lines);
    assert_eq!((result.done, result.stopped), (3, None));
}

#[test]
fn focus_outside_the_window_refuses_type_and_key() {
    for mode in [Mode::DryRun, Mode::Drive] {
        // A risk shortcut too: where the keys would go comes first.
        for line in [r#"type "x""#, "key tab", "key alt+f4"] {
            let mut fake = fake_with(tree_focused_on(""));
            let result = run(mode, &mut fake, line);

            let error = result.stopped.unwrap().error;
            assert_eq!(error.code, ErrorCode::Refused, "{mode:?}: {line}");
            assert!(
                error.message.contains("outside the session's window"),
                "{}",
                error.message
            );
            assert!(fake.received().is_empty(), "{mode:?}: {line}");
        }
    }
}

#[test]
fn background_mode_needs_drive_for_the_keys_wherever_focus_is() {
    // It posts no keys, so focus outside the window sends them nowhere.
    // Nobody is asked, about a risk shortcut neither.
    for line in [r#"type "x""#, "key tab", "key alt+f4"] {
        let mut fake = fake_with(tree_focused_on(""));
        let result = run(Mode::Background, &mut fake, line);
        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive), "{line}");
        assert!(fake.asked().is_empty(), "{line}");
        assert!(fake.received().is_empty(), "{line}");
    }
    // The answer is the one focus inside the window gets.
    for line in [r#"type "x""#, "key tab", "key alt+f4"] {
        let inside = run(Mode::Background, &mut fake(), line).stopped;
        let outside = run(Mode::Background, &mut fake_with(tree_focused_on("")), line).stopped;
        assert_eq!(outside, inside, "{line}");
    }
}

#[test]
fn a_risky_key_waits_for_the_person_in_drive_mode_and_for_nobody_in_background() {
    for (focus, line) in [
        ("To", "key alt+f4"),
        ("Send", "key enter"),
        ("Password", r#"type "hunter2""#),
    ] {
        for (mode, code, asked) in [
            (Mode::Background, ErrorCode::NeedsDrive, 0),
            (Mode::Auto, ErrorCode::NeedsConfirm, 1),
            (Mode::Drive, ErrorCode::NeedsConfirm, 1),
        ] {
            let mut fake = fake_with(tree_focused_on(focus));
            let result = run(mode, &mut fake, line);
            assert_eq!(stop_code(&result), Some(code), "{mode:?}: {line}");
            assert_eq!(fake.asked().len(), asked, "{mode:?}: {line}");
            assert!(fake.received().is_empty(), "{mode:?}: {line}");
        }
    }
}

#[test]
fn a_disabled_focused_element_refuses_type_and_key() {
    // #5 is disabled, and here it holds focus.
    for mode in MODES {
        for line in [r#"type "x""#, "key tab"] {
            let mut fake = fake_with(tree_focused_on("Archive"));
            let result = run(mode, &mut fake, line);
            assert_eq!(
                stop_code(&result),
                Some(ErrorCode::Refused),
                "{mode:?}: {line}"
            );
            assert!(fake.received().is_empty(), "{mode:?}: {line}");
        }
    }
}

#[test]
fn the_gate_judges_a_label_that_became_a_risk_word_after_the_snapshot() {
    // The snapshot saw focus on "To". Since then focus moved to "Save
    // draft", and that button now reads "Send now".
    let mut now = tree_focused_on("Save draft");
    now.children[0].name = "Send now".to_owned();
    for mode in WAIT {
        for line in ["key enter", r#"type "a b""#] {
            let (result, fake) = run_after_change(mode, now.clone(), line);

            let error = result.stopped.unwrap().error;
            assert_eq!(error.code, ErrorCode::NeedsConfirm, "{mode:?}: {line}");
            assert!(error.message.contains("Send now"), "{}", error.message);
            assert!(fake.received().is_empty(), "{mode:?}: {line}");
        }
    }

    // With its old label the same keys go through.
    let (result, _) = run_after_change(Mode::Drive, tree_focused_on("Save draft"), "key enter");
    assert_eq!(result.stopped, None);
}

#[test]
fn the_gate_judges_a_focused_element_the_snapshot_never_listed() {
    let password = tree_with_a_new_focused(Role::TextField, "PIN", true);
    let delete = tree_with_a_new_focused(Role::Button, "Delete all", false);
    for mode in WAIT {
        for (now, line) in [(&password, r#"type "1234""#), (&delete, "key space")] {
            let (result, fake) = run_after_change(mode, now.clone(), line);
            assert_eq!(
                stop_code(&result),
                Some(ErrorCode::NeedsConfirm),
                "{mode:?}: {line}"
            );
            assert!(fake.received().is_empty(), "{mode:?}: {line}");
        }
    }

    // A harmless newcomer takes the keys.
    let notes = tree_with_a_new_focused(Role::TextField, "Notes", false);
    let (result, fake) = run_after_change(Mode::Drive, notes, r#"type "1234""#);
    assert_eq!(result.stopped, None);
    assert_eq!(fake.received(), ["1", "2", "3", "4"].map(text));
}

#[test]
fn a_field_that_became_a_password_field_is_judged_as_one_for_a_key() {
    let now = tree_with("To", |to| to.state.password = true);
    for mode in WAIT {
        let (result, fake) = run_after_change(mode, now.clone(), "key a");
        assert_eq!(
            stop_code(&result),
            Some(ErrorCode::NeedsConfirm),
            "{mode:?}"
        );
        assert!(fake.received().is_empty(), "{mode:?}");
    }
}

#[test]
fn a_focused_element_disabled_since_the_snapshot_refuses_the_keys() {
    let now = tree_with("To", |to| to.state.enabled = false);
    for mode in MODES {
        let (result, fake) = run_after_change(mode, now.clone(), r#"type "x""#);
        assert_eq!(stop_code(&result), Some(ErrorCode::Refused), "{mode:?}");
        assert!(fake.received().is_empty(), "{mode:?}");
    }
}

#[test]
fn a_platform_that_cannot_say_what_has_focus_stops_the_line() {
    for mode in MODES {
        for line in [r#"type "x""#, "key tab"] {
            let mut fake = fake();
            let mut session = session(mode);
            let (number, _) = session.observe(&mut fake).unwrap();

            let error = Error::new(ErrorCode::Unsupported, "this OS cannot say what has focus");
            fail_after_the_stop_key(&mut fake, mode, error.clone());
            let result = session
                .run(&mut fake, number, &batch(&format!("{line}\nwait 1")))
                .unwrap();
            assert_eq!(result.stopped.unwrap().error, error, "{mode:?}: {line}");
            assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}: {line}");
            assert!(fake.received().is_empty(), "{mode:?}: {line}");
        }
    }
}
