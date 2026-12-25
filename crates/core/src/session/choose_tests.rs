//! `set` on a drop-down list that is a window of its own once it is open,
//! on a platform that opens, scrolls and closes one as LibreOffice does.

use std::time::{Duration, Instant};

use super::BatchResult;
use super::cut_tests::BEGUN;
use super::fixtures::{WINDOW, batch, fake_with, session, stop_code, tree_with};
use super::point_fixtures::window_at;
use super::stop_key_tests::{is_cut_at, moments, quiet};
use crate::actions::{Key, NamedKey, WindowChange};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Capabilities, Role};
use crate::platform::fake::FakePlatform;
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, InputKey, Placed, Platform, RawElement,
    Window, WindowHandle,
};

const LIST: WindowHandle = WindowHandle(77);
/// How many options show at a time, each 20 high, from 130 down.
const SHOWN: usize = 3;

/// The fixture screen with `To` as a closed list of `options` below it.
struct Screen {
    fake: FakePlatform,
    options: Vec<&'static str>,
    /// The option at the top of the open list.
    top: usize,
    /// How many more reads find the list on its way to `top`, half an
    /// option and more above where it ends.
    moving: usize,
    opens: bool,
    /// What the window that opens is, and whether what is in it can be
    /// selected or only pressed.
    root: (Role, bool),
    has_keyboard: bool,
    pointer: (i32, i32),
    keys: Vec<NamedKey>,
    clicks: usize,
    chosen: Vec<&'static str>,
}

impl Screen {
    fn new(options: &[&'static str]) -> Self {
        let tree = tree_with("To", |list| {
            list.role = Role::ComboBox;
            list.capabilities = Capabilities::default();
        });
        Self {
            fake: fake_with(tree),
            options: options.to_vec(),
            top: 0,
            moving: 0,
            opens: true,
            root: (Role::Window, true),
            has_keyboard: true,
            pointer: (0, 0),
            keys: Vec::new(),
            clicks: 0,
            chosen: Vec::new(),
        }
    }

    fn is_open(&mut self) -> bool {
        !self.fake.owned(WINDOW).unwrap().is_empty()
    }

    /// Shows the open list as it stands, `off` above its place.
    fn show(&mut self, off: i32) {
        let mut root = RawElement::new(ElementHandle(700), self.root.0, "");
        let shown = self.options.iter().enumerate().skip(self.top).take(SHOWN);
        for ((at, name), row) in shown.zip(0_i32..) {
            let handle = ElementHandle(701 + u64::try_from(at).unwrap());
            let mut option = RawElement::new(handle, Role::Other, *name);
            option.capabilities.select = self.root.1;
            option.capabilities.press = true;
            option.state.enabled = *name != "greyed";
            option.bounds = Some(Bounds {
                x: 100,
                y: 130 + 20 * row + off,
                width: 200,
                height: 20,
            });
            root.children.push(option);
        }
        let window = Window {
            handle: LIST,
            ..window_at(100, 130, 200, 60)
        };
        self.fake.set_owned(WINDOW, window, root);
    }

    fn click(&mut self) {
        let (x, y) = self.pointer;
        self.clicks += 1;
        if (x, y) == (200, 115) && self.opens {
            self.show(0);
        } else if self.is_open() && (130..190).contains(&y) {
            // What is pressed is what is there when the list stands still.
            let row = usize::try_from((y - 130) / 20).unwrap();
            self.chosen.push(self.options[self.top + row]);
            self.fake.close(LIST);
        }
    }

    fn key(&mut self, key: NamedKey) {
        assert!(
            self.is_open() && self.has_keyboard,
            "{key:?} went elsewhere"
        );
        self.keys.push(key);
        let last = self.options.len().saturating_sub(SHOWN);
        if key == NamedKey::Escape {
            return self.fake.close(LIST);
        }
        let top = if key == NamedKey::Home {
            0
        } else {
            last.min(self.top + SHOWN)
        };
        self.moving = if top == self.top { 0 } else { 2 };
        self.top = top;
    }
}

impl Platform for Screen {
    crate::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.fake.windows()
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        if window == LIST && self.is_open() {
            self.show(-15 * i32::try_from(self.moving).unwrap());
            self.moving = self.moving.saturating_sub(1);
        }
        self.fake.snapshot(window)
    }

    fn owned(&mut self, window: WindowHandle) -> Result<Vec<WindowHandle>, Error> {
        self.fake.owned(window)
    }

    fn keyboard_in(&mut self, window: WindowHandle) -> Result<WindowHandle, Error> {
        let list = self.has_keyboard && self.is_open();
        Ok(if list { LIST } else { window })
    }

    fn shows_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.fake.shows_at(window, x, y)
    }

    fn window(&mut self, of: WindowHandle, to: Option<WindowChange>) -> Result<Placed, Error> {
        self.fake.window(of, to)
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
        if let InputEvent::PointerMove { x, y } = event {
            self.pointer = (*x, *y);
        } else if let InputEvent::ButtonUp(_) = event {
            self.click();
        } else if let InputEvent::KeyDown(InputKey::Key(Key::Named(key))) = event {
            self.key(*key);
        }
        Ok(())
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.fake.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)
    }
}

fn run(screen: &mut Screen, mode: Mode, lines: &str) -> BatchResult {
    let mut session = session(mode);
    let (number, _) = session.observe(screen).unwrap();
    session.run(screen, number, &batch(lines)).unwrap()
}

/// What the line stopped with.
fn message(result: &BatchResult) -> &str {
    &result.stopped.as_ref().expect("it stopped").error.message
}

const LETTERS: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "h"];

#[test]
fn an_option_is_clicked_in_the_list_a_click_opened() {
    let mut screen = Screen::new(&LETTERS);
    // The elements of the snapshot are still there for the next line.
    let result = run(&mut screen, Mode::Drive, "set #4 \"b\"\nclick #2");
    assert_eq!((result.done, stop_code(&result)), (2, None));
    assert_eq!((screen.chosen, screen.clicks), (vec!["b"], 3));
    assert_eq!(screen.keys, []);
    // By its name, though it lists no `set`.
    let mut screen = Screen::new(&LETTERS);
    let result = run(&mut screen, Mode::Drive, r#"set combobox "To" "b""#);
    assert_eq!((stop_code(&result), screen.chosen), (None, vec!["b"]));
}

#[test]
fn an_option_out_of_view_is_gone_to_and_clicked_once_the_list_stands_still() {
    for (name, top) in [("e", 0), ("h", 0), ("a", 5)] {
        let mut screen = Screen::new(&LETTERS);
        screen.top = top;
        let result = run(&mut screen, Mode::Drive, &format!("set #4 \"{name}\""));
        assert_eq!(stop_code(&result), None, "{result:?}");
        assert_eq!(screen.chosen, [name]);
    }
}

#[test]
fn where_no_one_option_has_the_name_the_list_is_closed_and_nothing_is_chosen() {
    let options = ["one", "two", "two", "greyed", "three"];
    for (name, says) in [
        ("four", "it showed \"one\", \"two\", \"greyed\", \"three\""),
        ("One", "showed no option of exactly this name"),
        ("two", "several options"),
        ("greyed", "disabled"),
    ] {
        let mut screen = Screen::new(&options);
        let result = run(&mut screen, Mode::Drive, &format!("set #4 \"{name}\""));
        assert_eq!(stop_code(&result), Some(ErrorCode::Unsupported));
        assert!(message(&result).contains(says), "{}", message(&result));
        assert_eq!((screen.chosen.len(), screen.clicks), (0, 1));
        assert_eq!(screen.keys.last(), Some(&NamedKey::Escape));
        assert!(!screen.is_open());
    }
}

#[test]
fn a_list_without_the_keyboard_gets_no_key() {
    let mut screen = Screen::new(&LETTERS);
    screen.has_keyboard = false;
    let result = run(&mut screen, Mode::Drive, "set #4 \"h\"");
    assert_eq!(stop_code(&result), Some(ErrorCode::Unsupported));
    assert!(message(&result).contains("still open"));
    assert_eq!((screen.keys.len(), screen.clicks), (0, 1));
}

#[test]
fn a_dialog_that_opens_instead_gets_no_click_and_no_key() {
    for root in [(Role::Dialog, true), (Role::Window, false)] {
        let mut screen = Screen::new(&["OK", "Cancel"]);
        screen.root = root;
        for name in ["OK", "Yes"] {
            screen.clicks = 0;
            let result = run(&mut screen, Mode::Drive, &format!("set #4 \"{name}\""));
            assert_eq!(stop_code(&result), Some(ErrorCode::Unsupported));
            assert_eq!((screen.keys.len(), screen.clicks), (0, 1));
            assert!(screen.chosen.is_empty() && screen.is_open());
            screen.fake.close(LIST);
        }
    }
}

#[test]
fn a_click_that_opens_no_list_is_said() {
    let mut screen = Screen::new(&LETTERS);
    screen.opens = false;
    let result = run(&mut screen, Mode::Drive, "set #4 \"a\"");
    assert_eq!(stop_code(&result), Some(ErrorCode::Unsupported));
    assert!(message(&result).contains("opened no list"));
    assert_eq!((screen.keys.len(), screen.clicks), (0, 1));
}

#[test]
fn an_option_with_a_risk_word_is_asked_about_before_the_list_is_opened() {
    let line = "set #4 \"Delete all\"";
    let mut screen = Screen::new(&["Keep", "Delete all"]);
    let result = run(&mut screen, Mode::Drive, line);
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm));
    assert_eq!((screen.fake.asked().len(), screen.clicks), (1, 0));

    screen.fake.answer(Answer::Yes);
    let result = run(&mut screen, Mode::Drive, line);
    assert_eq!(stop_code(&result), None);
    assert_eq!(screen.chosen, ["Delete all"]);

    // Background mode opens no list, so nobody is asked.
    let mut screen = Screen::new(&["Keep", "Delete all"]);
    let result = run(&mut screen, Mode::Background, line);
    assert_eq!(stop_code(&result), Some(ErrorCode::NeedsDrive));
    assert_eq!((screen.fake.asked().len(), screen.clicks), (0, 0));
}

#[test]
fn a_dry_run_opens_no_list() {
    let mut screen = Screen::new(&LETTERS);
    let result = run(&mut screen, Mode::DryRun, "set #4 \"b\"");
    assert_eq!((stop_code(&result), screen.clicks), (None, 0));
}

#[test]
fn a_stop_part_way_says_how_far_the_clicks_came() {
    let mut seen = [false; 3];
    for looks in 2.. {
        let mut screen = Screen::new(&LETTERS);
        let mut session = session(Mode::Drive);
        let (number, _) = session.observe(&mut screen).unwrap();
        quiet(&mut screen.fake, looks);
        screen.fake.press(&moments([0, 300]));
        let line = batch("set #4 \"b\"");
        let result = session.run(&mut screen, number, &line).unwrap();
        if result.stopped.is_none() {
            break;
        }
        let far = match (screen.clicks, screen.pointer) {
            (0, (0, 0)) => {
                is_cut_at(&result, 1, "");
                continue;
            }
            (0, _) => "before a button was pressed",
            (1, _) => "after a click, and its list may still be open",
            _ => "after the click on the option, which may or may not be chosen",
        };
        seen[screen.clicks] = true;
        is_cut_at(&result, 1, &format!("{BEGUN} {far}, and then: "));
    }
    assert_eq!(seen, [true; 3]);
}
