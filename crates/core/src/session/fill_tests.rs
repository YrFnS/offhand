//! `set` on a field that only the keyboard writes, in a window that has one
//! as a page in Chromium does.

use std::time::{Duration, Instant};

use super::BatchResult;
use super::fixtures::{batch, fake_with, handle, session, show, stop_code, tree_with};
use crate::actions::{Key, NamedKey, WindowChange};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::FakePlatform;
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, InputKey, Modifier, Placed, Platform,
    RawElement, Window, WindowHandle,
};

const FIELD: ElementHandle = ElementHandle(40);
/// Another field of the page, #9.
const OTHER: ElementHandle = ElementHandle(90);

/// The fixture screen with #4 as such a field, which holds "old", and one
/// more field. #4 always says that it has the keyboard.
struct Screen {
    fake: FakePlatform,
    text: String,
    /// What has the keyboard, whatever the field says.
    keyboard: Option<ElementHandle>,
    /// What has it once the field was told to take it.
    given: Option<ElementHandle>,
    /// The page moves it on there once it has read this many keys.
    moves: Option<(usize, Option<ElementHandle>)>,
    /// What came to something else than the field.
    elsewhere: String,
    selected: bool,
    ctrl: bool,
    /// What the app has not read yet, and how much of it it reads between
    /// two looks at the field.
    queue: Vec<InputEvent>,
    reads: usize,
    /// How many keys the app has read.
    keys: usize,
    /// The most characters the field takes.
    most: usize,
    /// What the window shows once the field was told to take the keyboard.
    then: Option<RawElement>,
    /// Every event posted, whatever came of it.
    posted: usize,
}

/// The fixture tree with #4 called `name` as such a field, and #9 `other`.
fn page(name: &str, other: &str) -> RawElement {
    let mut root = tree_with("To", |field| {
        field.name = name.to_owned();
        field.capabilities.set_value = false;
        field.capabilities.typed = true;
    });
    let twin = root.children.iter().find(|one| one.handle == FIELD);
    let mut twin = twin.expect("the field").clone();
    (twin.handle, twin.name) = (OTHER, other.to_owned());
    root.children.push(twin);
    for child in &mut root.children {
        child.identity = Some(child.handle.0);
    }
    root
}

impl Screen {
    fn new(page: RawElement) -> Self {
        Self {
            fake: fake_with(page),
            text: "old".to_owned(),
            keyboard: None,
            given: Some(FIELD),
            moves: None,
            elsewhere: String::new(),
            selected: false,
            ctrl: false,
            queue: Vec::new(),
            reads: usize::MAX,
            keys: 0,
            most: usize::MAX,
            then: None,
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
                    self.key("<all>", |screen| screen.selected = true);
                }
                InputEvent::KeyDown(InputKey::Key(Key::Named(NamedKey::Delete))) => {
                    self.key("<delete>", |screen| screen.put(""));
                }
                InputEvent::Text(typed) => self.key(&typed, |screen| screen.put(&typed)),
                InputEvent::KeyUp(_) => {}
                InputEvent::KeyDown(_)
                | InputEvent::PointerMove { .. }
                | InputEvent::ButtonDown(_)
                | InputEvent::ButtonUp(_)
                | InputEvent::Wheel { .. } => panic!("{event:?} is no key of `set`"),
            }
        }
    }

    fn key(&mut self, said: &str, does: impl FnOnce(&mut Self)) {
        if self.keyboard == Some(FIELD) {
            does(self);
        } else {
            self.elsewhere.push_str(said);
        }
        self.keys += 1;
        if let Some((_, to)) = self.moves.filter(|(keys, _)| *keys == self.keys) {
            self.keyboard = to;
        }
    }

    fn put(&mut self, typed: &str) {
        if std::mem::take(&mut self.selected) {
            self.text.clear();
        }
        self.text.push_str(typed);
        self.text = self.text.chars().take(self.most).collect();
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

    fn focused(&mut self, _: WindowHandle) -> Result<Option<RawElement>, Error> {
        let has = self.keyboard.map(|has| self.fake.element(has));
        has.transpose()
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        let mut now = self.fake.element(element)?;
        if element == FIELD {
            self.read_keys();
            now.value = Some(self.text.clone());
        }
        Ok(now)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        assert_eq!((element, action), (FIELD, &ElementAction::Focus));
        self.keyboard = self.given;
        if let Some(then) = self.then.take() {
            show(&mut self.fake, then);
        }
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
    let result = session.run(screen, number, &batch(line)).unwrap();
    // The app reads what is left.
    screen.reads = usize::MAX;
    screen.read_keys();
    result
}

/// What the line stopped with.
fn message(result: &BatchResult) -> &str {
    &result.stopped.as_ref().expect("it stopped").error.message
}

#[test]
fn the_text_of_the_field_is_replaced_from_the_keyboard() {
    for (line, text) in [
        ("set #4 \"Sam Ali\"", "Sam Ali"),
        ("set \"To\" \"Sam\"", "Sam"),
        ("set #4 \"old\"", "old"),
        ("set #4 \"\"", ""),
    ] {
        for (reads, held) in [(usize::MAX, "old"), (1, "old"), (1, "")] {
            let mut screen = Screen::new(page("To", "Cc"));
            (screen.reads, screen.text) = (reads, held.to_owned());
            let result = run(&mut screen, Mode::Drive, line);
            assert_eq!(stop_code(&result), None, "{line}: {result:?}");
            assert_eq!((&*screen.text, &*screen.elsewhere), (text, ""), "{line}");
        }
    }
}

#[test]
fn a_field_without_the_keyboard_gets_no_key_whatever_it_says() {
    // The other field has the same role, name and place.
    for has in [Some(OTHER), None] {
        let mut screen = Screen::new(page("To", "To"));
        screen.given = has;
        let result = run(&mut screen, Mode::Drive, "set #4 \"Sam\"");
        assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef));
        assert!(message(&result).contains("does not have the keyboard"));
        assert_eq!((&*screen.text, screen.posted), ("old", 0));
    }
}

#[test]
fn what_is_left_is_not_typed_once_the_keyboard_moved_on() {
    // After the key that selects, after the first character, after three.
    for (keys, held) in [(1, "old"), (2, "S"), (4, "Sam")] {
        for (to, reads) in [(Some(OTHER), usize::MAX), (Some(OTHER), 1), (None, 1)] {
            let mut screen = Screen::new(page("To", "To"));
            (screen.moves, screen.reads) = (Some((keys, to)), reads);
            let result = run(&mut screen, Mode::Drive, "set #4 \"Sam Ali\"");
            assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef), "{keys}");
            assert_eq!((&*screen.text, &*screen.elsewhere), (held, ""), "{keys}");
        }
    }
    // The last character may move it: nothing is left.
    let mut screen = Screen::new(page("To", "To"));
    screen.moves = Some((4, Some(OTHER)));
    let result = run(&mut screen, Mode::Drive, "set #4 \"Sam\"");
    assert_eq!((stop_code(&result), &*screen.text), (None, "Sam"));
}

#[test]
fn a_field_that_reads_otherwise_is_not_told_as_set() {
    for (most, held) in [(2, "Sa"), (0, "")] {
        let mut screen = Screen::new(page("To", "Cc"));
        screen.most = most;
        let result = run(&mut screen, Mode::Drive, "set #4 \"Sam\"");
        assert_eq!(stop_code(&result), Some(ErrorCode::Unsupported));
        assert!(message(&result).contains("does not read as that text"));
        assert_eq!(screen.text, held);
    }
}

#[test]
fn a_line_that_cannot_run_types_nothing_and_asks_nobody() {
    for (mode, line, code, says) in [
        (
            Mode::Background,
            "set #4 \"Sam\"",
            ErrorCode::NeedsDrive,
            "only drive mode sets it",
        ),
        (
            Mode::Drive,
            "set #4 \"a\\nb\"",
            ErrorCode::Unsupported,
            "then `type` the text",
        ),
        (
            Mode::DryRun,
            "set #4 \"a\\tb\"",
            ErrorCode::Unsupported,
            "then `type` the text",
        ),
    ] {
        // One that a person would be asked about.
        let mut screen = Screen::new(page("Card number", "Cc"));
        let result = run(&mut screen, mode, line);
        assert_eq!(stop_code(&result), Some(code), "{line}");
        assert!(message(&result).contains(says), "{line}");
        assert_eq!((screen.posted, screen.fake.asked().len()), (0, 0));
    }
    let mut screen = Screen::new(page("To", "Cc"));
    let result = run(&mut screen, Mode::DryRun, "set #4 \"Sam\"");
    assert_eq!((stop_code(&result), screen.posted), (None, 0));
}

#[test]
fn a_secret_or_a_risk_word_is_asked_about_before_the_field_is_touched() {
    let mut password = page("PIN", "Cc");
    password.children[2].state.password = true;
    for (page, line) in [
        (password, "set #4 \"4711\""),
        (page("Card number", "Cc"), "set #4 \"4711\""),
        (page("Send to", "Cc"), "set #4 \"Sam Ali\""),
    ] {
        let mut screen = Screen::new(page.clone());
        let result = run(&mut screen, Mode::Drive, line);
        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm), "{line}");
        assert_eq!((screen.posted, screen.fake.asked().len()), (0, 1));
        assert!(screen.fake.received().is_empty(), "the field was touched");

        let mut screen = Screen::new(page.clone());
        screen.fake.answer(Answer::Yes);
        let result = run(&mut screen, Mode::Drive, line);
        assert_eq!(stop_code(&result), None, "{result:?}");
        assert_eq!(format!("set #4 \"{}\"", screen.text), line);

        // What it says of a line cut short tells nothing of the text.
        let mut screen = Screen::new(page);
        screen.fake.answer(Answer::Yes);
        screen.moves = Some((3, Some(OTHER)));
        let result = run(&mut screen, Mode::Drive, line);
        assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef));
        let said = message(&result).replace("#4", "");
        assert!(!said.contains(char::is_numeric), "{said}");
    }
}

#[test]
fn a_field_that_turns_into_another_as_it_takes_the_keyboard_gets_no_key() {
    let mut hides = page("To", "Cc");
    hides.children[2].state.password = true;
    let mut button = page("To", "Cc");
    button.children[2].role = Role::Button;
    for then in [hides, button, page("Card number", "Cc")] {
        let mut screen = Screen::new(page("To", "Cc"));
        screen.then = Some(then);
        let result = run(&mut screen, Mode::Drive, "set #4 \"Sam\"");
        assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef));
        assert_eq!((screen.posted, screen.fake.asked().len()), (0, 0));
    }
    assert_eq!(FIELD, handle(4));
}
