//! Part way through a drive `type` or `key` line, a tab, a line break or a
//! key can move the keyboard: the element that has it then is judged again
//! before the next character.

use std::time::{Duration, Instant};

use super::fixtures::{fake, fake_with, run, show, stop_code, tree_focused_on, tree_with};
use crate::actions::{Key, NamedKey};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, InputKey, Platform, RawElement, Window,
    WindowHandle,
};

/// A fake whose keyboard moves, to the element `next` holds it on, when a
/// Tab or Enter key or a typed tab, line break or space goes through.
pub(super) struct Moves {
    pub(super) fake: FakePlatform,
    /// Where the keyboard goes before `next`, the last of them first.
    pub(super) steps: Vec<RawElement>,
    next: Option<RawElement>,
    /// The first click brings `next` as well.
    pub(super) on_click: bool,
    /// It cannot say what is at a point, before `next` is there and after.
    pub(super) blind: (bool, bool),
    /// What is around the element at a point before `next` is there, and after.
    pub(super) was_around: Vec<RawElement>,
    pub(super) around: Vec<RawElement>,
    /// How long it takes to say so.
    pub(super) slow: Duration,
    /// How long a press of a button takes to post, as on Linux, where the
    /// button stays down that long.
    pub(super) held: Duration,
    /// What the screen shows once a question has been answered.
    after_answer: Option<RawElement>,
}

impl Moves {
    pub(super) fn to(next: RawElement) -> Self {
        Self {
            fake: fake(),
            steps: Vec::new(),
            next: Some(next),
            on_click: false,
            blind: (false, false),
            was_around: Vec::new(),
            around: Vec::new(),
            slow: Duration::ZERO,
            held: Duration::ZERO,
            after_answer: None,
        }
    }
}

impl Platform for Moves {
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

    fn said_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<Vec<RawElement>, Error> {
        std::thread::sleep(self.slow);
        let (before, after) = self.blind;
        if if self.next.is_some() { before } else { after } {
            return Ok(Vec::new());
        }
        let mut all: Vec<_> = self.fake.element_at(window, x, y)?.into_iter().collect();
        let around = if self.next.is_some() {
            &self.was_around
        } else {
            &self.around
        };
        all.extend_from_slice(around);
        Ok(all)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.fake.act(element, action)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.fake.input(event)?;
        if matches!(event, InputEvent::ButtonDown(_)) {
            std::thread::sleep(self.held);
        }
        let named = |key: &InputKey| {
            matches!(
                key,
                InputKey::Key(Key::Named(
                    NamedKey::Tab | NamedKey::Enter | NamedKey::Space
                ))
            )
        };
        let moves = if let InputEvent::KeyUp(key) = event {
            named(key)
        } else {
            matches!(event, InputEvent::Text(text) if ["\t", "\n", "\r", " "].contains(&text.as_str()))
                || (self.on_click && matches!(event, InputEvent::ButtonUp(_)))
        };
        if moves && let Some(next) = self.steps.pop().or_else(|| self.next.take()) {
            show(&mut self.fake, next);
        }
        Ok(())
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        let answer = self.fake.confirm(question, wait);
        if let Some(next) = self.after_answer.take() {
            show(&mut self.fake, next);
        }
        answer
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)
    }
}

pub(super) fn plain_next() -> RawElement {
    let mut root = tree_focused_on("");
    let mut field = RawElement::new(ElementHandle(900), Role::TextField, "Subject");
    field.state.focused = true;
    root.children.push(field);
    root
}

fn text(typed: &str) -> Received {
    Received::Input(InputEvent::Text(typed.to_owned()))
}

fn texts(fake: &FakePlatform) -> Vec<String> {
    let typed = |received: &Received| {
        let Received::Input(InputEvent::Text(text)) = received else {
            return None;
        };
        Some(text.clone())
    };
    fake.received().iter().filter_map(typed).collect()
}

pub(super) fn go(screen: &mut Moves, lines: &str) -> Option<ErrorCode> {
    stop_code(&run(Mode::Drive, screen, lines))
}

#[test]
fn a_key_after_a_press_that_moves_the_keyboard_to_a_password_field_asks() {
    for line in [
        "key tab a",
        "key enter a",
        "key tab shift+a",
        "key tab ctrl+v",
    ] {
        let mut screen = Moves::to(tree_focused_on("Password"));
        let result = run(Mode::Drive, &mut screen, line);
        let stop = result.stopped.expect(line);
        assert_eq!(stop.error.code, ErrorCode::NeedsConfirm, "{line}");
        assert!(stop.error.message.contains("types into a password field"));
        assert!(
            stop.error
                .message
                .contains("the first 1 of the 2 presses were posted, and then: ")
        );
        assert_eq!(screen.fake.asked().len(), 1, "{line}");
        // The first press went, and nothing after it.
        assert_eq!(screen.fake.received().len(), 2, "{line}");
    }
}

#[test]
fn a_yes_lets_the_rest_of_the_line_run() {
    let mut screen = Moves::to(tree_focused_on("Password"));
    screen.fake.answer(Answer::Yes);
    assert_eq!(go(&mut screen, "key tab a"), None);
    assert_eq!(screen.fake.received().len(), 4);
    assert_eq!(screen.fake.asked().len(), 1);
}

#[test]
fn between_plain_fields_nothing_is_asked() {
    for line in ["key tab a", "key enter a", "key tab a tab b"] {
        let mut screen = Moves::to(plain_next());
        assert_eq!(go(&mut screen, line), None, "{line}");
        assert!(screen.fake.asked().is_empty(), "{line}");
    }
    let mut screen = Moves::to(plain_next());
    assert_eq!(go(&mut screen, "type \"sam\\tlee\""), None);
    assert!(screen.fake.asked().is_empty());
    assert_eq!(texts(&screen.fake).concat(), "sam\tlee");
}

#[test]
fn text_after_a_tab_that_reaches_a_password_field_waits_for_a_yes() {
    let mut screen = Moves::to(tree_focused_on("Password"));
    let result = run(Mode::Drive, &mut screen, "type \"sam\\thunter2\"");
    let stop = result.stopped.unwrap();
    assert_eq!(stop.error.code, ErrorCode::NeedsConfirm);
    assert!(
        stop.error
            .message
            .contains("the first 4 of the 11 characters were posted, and then: ")
    );
    assert_eq!(texts(&screen.fake), ["s", "a", "m", "\t"].map(String::from));
    let [(question, _)] = screen.fake.asked() else {
        panic!("one question")
    };
    assert!(question.contains("Command: type (7 characters, not shown)\n"));
    assert!(!question.contains("hunter"), "{question}");

    let mut screen = Moves::to(tree_focused_on("Password"));
    screen.fake.answer(Answer::Yes);
    assert_eq!(go(&mut screen, "type \"sam\\thunter2\""), None);
    assert_eq!(texts(&screen.fake).concat(), "sam\thunter2");
}

#[test]
fn text_with_a_line_break_in_a_plain_field_runs_whole_and_unasked() {
    let mut fake = fake();
    let result = run(Mode::Drive, &mut fake, "type \"a\\nb\"");
    assert_eq!(result.stopped, None);
    assert!(fake.asked().is_empty());
    assert_eq!(fake.received(), [text("a"), text("\n"), text("b")]);
}

#[test]
fn a_keyboard_that_ends_up_nowhere_stops_the_line() {
    let mut screen = Moves::to(tree_focused_on(""));
    assert_eq!(go(&mut screen, "key tab a"), Some(ErrorCode::Refused));
    assert_eq!(screen.fake.received().len(), 2);
}

#[test]
fn ctrl_with_alt_makes_a_character_and_either_alone_does_not() {
    let in_password = tree_focused_on("Password");
    for mode in [Mode::DryRun, Mode::Drive] {
        let result = run(mode, &mut fake_with(in_password.clone()), "key ctrl+alt+q");
        assert_eq!(
            stop_code(&result),
            Some(ErrorCode::NeedsConfirm),
            "{mode:?}"
        );
        for line in ["key ctrl+q", "key alt+q"] {
            let result = run(mode, &mut fake_with(in_password.clone()), line);
            assert_eq!(result.stopped, None, "{mode:?} {line}");
        }
    }
}

#[test]
fn a_field_that_is_no_longer_a_password_field_is_not_asked_about() {
    let plain = tree_with("Password", |field| {
        field.state.password = false;
        field.state.focused = true;
    });
    let mut screen = Moves::to(plain);
    // The snapshot lists #8 as a password field; the screen says otherwise.
    assert_eq!(go(&mut screen, "key tab a"), None);
    assert!(screen.fake.asked().is_empty());
}

#[test]
fn a_dry_run_does_not_say_text_after_a_mover_would_run_unasked() {
    for line in [
        "key tab a",
        "key enter shift+a",
        "key tab shift+enter",
        "key enter*2",
        "key shift+space*2",
        "type \"a\\tb\"",
        "type \"a\\nb\"",
    ] {
        let result = run(Mode::DryRun, &mut fake(), line);
        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm), "{line}");
    }
    for line in [
        "key a tab",
        "key tab",
        "key a b",
        "type \"ab\\n\"",
        "type \"ab\"",
    ] {
        let result = run(Mode::DryRun, &mut fake(), line);
        assert_eq!(result.stopped, None, "{line}");
    }
}

fn password_named(name: &str) -> RawElement {
    let mut root = tree_focused_on("Password");
    let field = root.children.iter_mut().find(|one| one.name == "Password");
    field.unwrap().name = name.to_owned();
    root
}

#[test]
fn a_press_that_activates_what_the_keyboard_reached_is_judged_on_it() {
    for line in [
        "key tab enter",
        "key tab space",
        "key tab shift+tab enter",
        "key tab shift+enter",
        "key tab shift+space",
    ] {
        let mut screen = Moves::to(tree_focused_on("Send"));
        let stop = run(Mode::Drive, &mut screen, line).stopped.expect(line);
        assert_eq!(stop.error.code, ErrorCode::NeedsConfirm, "{line}");
        assert!(stop.error.message.contains("matches the risk word `send`"));
        assert_eq!(screen.fake.asked().len(), 1, "{line}");
    }
    for line in ["key tab enter", "key tab space"] {
        let mut screen = Moves::to(tree_focused_on("Save draft"));
        assert_eq!(go(&mut screen, line), None, "{line}");
        assert!(screen.fake.asked().is_empty(), "{line}");
    }
}

#[test]
fn a_space_can_move_the_keyboard_for_the_press_after_it() {
    let mut screen = Moves::to(tree_focused_on("Password"));
    let stop = run(Mode::Drive, &mut screen, "key space a")
        .stopped
        .unwrap();
    assert_eq!(stop.error.code, ErrorCode::NeedsConfirm);
    assert!(
        stop.error
            .message
            .contains("the first 1 of the 2 presses were posted, and then: ")
    );
    // Characters that follow characters move nothing.
    for line in ["key a b", "key ctrl+a ctrl+c", "key down*3", "key tab*2"] {
        let result = run(Mode::DryRun, &mut fake(), line);
        assert_eq!(result.stopped, None, "{line}");
    }
}

#[test]
fn an_answer_for_one_field_does_not_cover_another() {
    let mut screen = Moves::to(tree_focused_on("Password"));
    screen.fake.answer(Answer::Yes);
    // While the question was open the keyboard went to another password field.
    screen.after_answer = Some(password_named("PIN"));
    let stop = run(Mode::Drive, &mut screen, "key tab a").stopped.unwrap();
    assert_eq!(stop.error.code, ErrorCode::StaleRef);
    assert!(
        stop.error
            .message
            .contains("the first 1 of the 2 presses were posted, and then: ")
    );
    assert_eq!(screen.fake.received().len(), 2);
}

#[test]
fn a_disabled_field_the_keyboard_reached_takes_no_keys() {
    let disabled = tree_with("To", |to| {
        to.state.enabled = false;
        to.state.focused = true;
    });
    let mut screen = Moves::to(disabled);
    let stop = run(Mode::Drive, &mut screen, "key tab a").stopped.unwrap();
    assert_eq!(stop.error.code, ErrorCode::Refused);
    assert!(
        stop.error
            .message
            .contains("the first 1 of the 2 presses were posted, and then: ")
    );
    assert_eq!(screen.fake.received().len(), 2);
}
