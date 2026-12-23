//! `set` on a field that only the keyboard writes, on a platform that has
//! one as a page in Chromium does.

use std::time::{Duration, Instant};

use super::BatchResult;
use super::fixtures::{batch, fake_with, session, stop_code, tree_with};
use crate::actions::{Key, NamedKey, WindowChange};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, InputKey, Modifier, Placed, Platform,
    RawElement, Window, WindowHandle,
};

/// The fixture screen with `To` as such a field, which holds "old".
struct Screen {
    fake: FakePlatform,
    field: ElementHandle,
    text: String,
    focused: bool,
    selected: bool,
    ctrl: bool,
    /// The keys the app has not read yet, and how many it reads between two
    /// looks at the field.
    queue: Vec<InputEvent>,
    reads: usize,
    /// It takes the keyboard when it is told to.
    takes_keyboard: bool,
    /// It can be written, though it says so either way.
    writes: bool,
    /// Every key and character posted, whatever came of it.
    posted: usize,
}

impl Screen {
    fn new() -> Self {
        let tree = tree_with("To", |field| {
            field.capabilities.set_value = false;
            field.capabilities.typed = true;
            field.state.focused = false;
        });
        let field = tree.children.iter().find(|one| one.name == "To");
        let field = field.expect("the field").handle;
        Self {
            fake: fake_with(tree),
            field,
            text: "old".to_owned(),
            focused: false,
            selected: false,
            ctrl: false,
            queue: Vec::new(),
            reads: usize::MAX,
            takes_keyboard: true,
            writes: true,
            posted: 0,
        }
    }

    /// The app reads the keys that wait for it.
    fn read_keys(&mut self) {
        let many = self.reads.min(self.queue.len());
        for event in self.queue.drain(..many).collect::<Vec<_>>() {
            match event {
                InputEvent::KeyDown(InputKey::Modifier(Modifier::Ctrl)) => self.ctrl = true,
                InputEvent::KeyUp(InputKey::Modifier(Modifier::Ctrl)) => self.ctrl = false,
                InputEvent::KeyDown(InputKey::Key(Key::Char('a'))) if self.ctrl => {
                    self.selected = true;
                }
                InputEvent::KeyDown(InputKey::Key(Key::Named(NamedKey::Delete))) => self.put(""),
                InputEvent::Text(typed) => self.put(&typed),
                InputEvent::PointerMove { .. }
                | InputEvent::ButtonDown(_)
                | InputEvent::ButtonUp(_)
                | InputEvent::Wheel { .. }
                | InputEvent::KeyDown(_)
                | InputEvent::KeyUp(_) => {}
            }
        }
    }

    fn put(&mut self, typed: &str) {
        assert!(self.focused, "{typed:?} went elsewhere");
        if self.writes {
            if std::mem::take(&mut self.selected) {
                self.text.clear();
            }
            self.text.push_str(typed);
        }
    }
}

impl Platform for Screen {
    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.fake.windows()
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.fake.snapshot(window)
    }

    fn window(&mut self, of: WindowHandle, to: Option<WindowChange>) -> Result<Placed, Error> {
        self.fake.window(of, to)
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.fake.focused(window)
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        let mut now = self.fake.element(element)?;
        if element == self.field {
            self.read_keys();
            now.value = Some(self.text.clone());
            now.state.focused = self.focused;
        }
        Ok(now)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.focused |=
            (element, action) == (self.field, &ElementAction::Focus) && self.takes_keyboard;
        self.fake.act(element, action)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.posted += 1;
        self.queue.push(event.clone());
        Ok(())
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.fake.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)
    }
}

fn run(screen: &mut Screen, mode: Mode, line: &str) -> BatchResult {
    let mut session = session(mode);
    let (number, _) = session.observe(screen).unwrap();
    session.run(screen, number, &batch(line)).unwrap()
}

/// What the line stopped with.
fn message(result: &BatchResult) -> &str {
    &result.stopped.as_ref().expect("it stopped").error.message
}

#[test]
fn the_text_of_the_field_is_replaced_from_the_keyboard() {
    for (line, text) in [("set #4 \"Sam Ali\"", "Sam Ali"), ("set #4 \"\"", "")] {
        let mut screen = Screen::new();
        let result = run(&mut screen, Mode::Drive, line);
        assert_eq!(stop_code(&result), None, "{result:?}");
        assert_eq!(screen.text, text);
    }
}

#[test]
fn the_line_ends_only_when_the_app_has_read_its_keys() {
    let mut screen = Screen::new();
    screen.reads = 3;
    let result = run(&mut screen, Mode::Drive, "set #4 \"Sam Ali\"");
    assert_eq!(stop_code(&result), None, "{result:?}");
    assert_eq!((screen.text.as_str(), screen.queue.len()), ("Sam Ali", 0));
}

#[test]
fn a_field_without_the_keyboard_gets_no_key() {
    let mut screen = Screen::new();
    screen.takes_keyboard = false;
    let result = run(&mut screen, Mode::Drive, "set #4 \"Sam\"");
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert!(message(&result).contains("did not take the keyboard"));
    assert_eq!(screen.posted, 0);
}

#[test]
fn a_field_that_keeps_its_text_is_not_told_as_set() {
    let mut screen = Screen::new();
    screen.writes = false;
    let result = run(&mut screen, Mode::Drive, "set #4 \"Sam\"");
    assert_eq!(stop_code(&result), Some(ErrorCode::Unsupported));
    assert!(message(&result).contains("reads as it did before"));
    // It has the text it was to have.
    let result = run(&mut screen, Mode::Drive, "set #4 \"old\"");
    assert_eq!(stop_code(&result), None);
}

#[test]
fn a_line_that_cannot_run_types_nothing_and_asks_nobody() {
    for (mode, line, code) in [
        (Mode::Background, "set #4 \"Sam\"", ErrorCode::NeedsDrive),
        (Mode::Drive, "set #4 \"a\\nb\"", ErrorCode::Unsupported),
        (Mode::Drive, "set #4 \"a\\tb\"", ErrorCode::Unsupported),
    ] {
        let mut screen = Screen::new();
        let result = run(&mut screen, mode, line);
        assert_eq!(stop_code(&result), Some(code), "{line}");
        assert_eq!((screen.posted, screen.fake.asked().len()), (0, 0));
    }
    let result = run(&mut Screen::new(), Mode::DryRun, "set #4 \"Sam\"");
    assert_eq!(stop_code(&result), None);
}

#[test]
fn a_password_is_asked_about_before_it_is_typed() {
    let mut screen = Screen::new();
    let tree = tree_with("Password", |field| {
        field.capabilities.set_value = false;
        field.capabilities.typed = true;
    });
    screen.fake = fake_with(tree);
    let result = run(&mut screen, Mode::Drive, "set #8 \"hunter2\"");
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm));
    assert_eq!((screen.posted, screen.fake.asked().len()), (0, 1));
}
