//! Drive mode on a platform that says which of its windows has the
//! keyboard and where a drop-down list shows: a dialog that opens part way
//! through a line gets none of its text, and a list is part of the window
//! that opened it.

use std::time::{Duration, Instant};

use super::fixtures::{WINDOW, batch, fake, session, stop_code, tree};
use super::owned_tests::{DIALOG, dialog, dialog_window};
use crate::actions::Key;
use crate::config::{Drive, Limits};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Filter};
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, Platform, RawElement, Window, WindowHandle,
};

/// The fixture screen as a desktop with a window manager answers for it.
pub(super) struct Desk {
    pub fake: FakePlatform,
    /// How many more times the keyboard is found in the window, before a
    /// dialog has it.
    stays: usize,
    /// The list that `popup_at` finds, and the window that opened it.
    pub popup: Option<(WindowHandle, Bounds)>,
    /// The window that cannot be read.
    unread: Option<WindowHandle>,
    /// Once this many events went out, this window is on top.
    pub covers_after: Option<(usize, Bounds)>,
    /// Where the person's own hand keeps the pointer, whatever is posted.
    pub hand: Option<(i32, i32)>,
    /// This desktop cannot say where the pointer is.
    pub blind: bool,
}

impl Desk {
    pub(super) const fn new(fake: FakePlatform) -> Self {
        Self {
            fake,
            stays: usize::MAX,
            popup: None,
            unread: None,
            covers_after: None,
            hand: None,
            blind: false,
        }
    }
}

impl Platform for Desk {
    crate::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.fake.windows()
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        if self.unread == Some(window) {
            return Err(Error::new(ErrorCode::Refused, "no frame is this window"));
        }
        self.fake.snapshot(window)
    }

    fn owned(&mut self, window: WindowHandle) -> Result<Vec<WindowHandle>, Error> {
        self.fake.owned(window)
    }

    fn keyboard_in(&mut self, window: WindowHandle) -> Result<WindowHandle, Error> {
        let here = self.stays > 0;
        self.stays = self.stays.saturating_sub(1);
        Ok(if here { window } else { DIALOG })
    }

    fn popup_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        let shown = |(of, bounds): (WindowHandle, Bounds)| of == window && bounds.holds(x, y);
        Ok(self.popup.is_some_and(shown))
    }

    fn shows_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.fake.shows_at(window, x, y)
    }

    fn window(
        &mut self,
        window: WindowHandle,
        to: Option<crate::actions::WindowChange>,
    ) -> Result<crate::platform::Placed, Error> {
        self.fake.window(window, to)
    }

    fn pointer(&mut self) -> Result<(i32, i32), Error> {
        if self.blind {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "no pointer is read here",
            ));
        }
        self.hand.map_or_else(|| self.fake.pointer(), Ok)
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
        self.fake.input(event)?;
        if let Some((_, cover)) =
            (self.covers_after).filter(|(events, _)| *events == self.fake.received().len())
        {
            self.fake.set_covers(&[cover]);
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

/// Runs `line` in drive mode while the keyboard is found in the window
/// `stays` times, and gives the code it stopped with and what was posted.
fn typed(stays: usize, line: &str) -> (Option<ErrorCode>, usize) {
    let mut desk = Desk::new(fake());
    desk.stays = stays;
    desk.fake.answer(Answer::Yes);
    let mut session = session(Mode::Drive);
    let (number, _) = session.observe(&mut desk).unwrap();
    let result = session.run(&mut desk, number, &batch(line)).unwrap();
    (stop_code(&result), desk.fake.received().len())
}

#[test]
fn a_dialog_that_opens_while_a_line_types_gets_none_of_the_rest() {
    // The keyboard is looked for once before the field is judged, and
    // then before each character.
    let stale = Some(ErrorCode::StaleRef);
    assert_eq!(typed(4, r#"type "abcSECRET""#), (stale, 3));
    // One that opens between the look at the field and the first character.
    assert_eq!(typed(1, r#"type "SECRET""#), (stale, 0));
    assert_eq!(typed(1, "key ctrl+a"), (stale, 0));
    assert_eq!(typed(usize::MAX, r#"type "SECRET""#), (None, 6));
}

#[test]
fn a_dialog_that_a_key_opens_ends_no_line() {
    // It opens as `h` goes down, and both keys are let go.
    assert_eq!(typed(3, "key ctrl+h"), (None, 4));
    // The rest after a line break is judged again, where the keyboard is.
    assert_eq!(typed(4, r#"type "ab\ncd""#), (None, 5));
}

#[test]
fn a_dialog_that_a_press_opens_gets_none_of_its_repeats() {
    // The keyboard is looked for before the button is judged and before the
    // first press; the dialog has it when the second one is due.
    let stale = Some(ErrorCode::StaleRef);
    assert_eq!(typed(2, "key enter*3"), (stale, 2));
    // Shift going down is one look more.
    assert_eq!(typed(3, "key shift+space*2"), (stale, 4));
}

/// Runs `lines` in drive mode on a screen where `popup` is open and other
/// windows cover `covers`.
fn clicked(
    lines: &str,
    popup: Option<(WindowHandle, Bounds)>,
    covers: &[Bounds],
) -> Option<ErrorCode> {
    let mut desk = Desk::new(fake());
    desk.fake.set_owned(WINDOW, dialog_window(), dialog());
    desk.fake.set_covers(covers);
    desk.popup = popup;
    let mut session = session(Mode::Drive);
    let (number, _) = session.observe(&mut desk).unwrap();
    stop_code(&session.run(&mut desk, number, &batch(lines)).unwrap())
}

#[test]
fn a_list_open_over_a_window_is_part_of_the_window_that_opened_it() {
    let around = |x: i32, y: i32| Bounds {
        x: x - 50,
        y: y - 50,
        width: 100,
        height: 100,
    };
    let refused = Some(ErrorCode::Refused);
    // "Cancel", at 850,650, as an item of the dialog's list.
    let cover = around(850, 650);
    assert_eq!(clicked("click #4", None, &[cover]), refused);
    let list = |of: WindowHandle| Some((of, cover));
    assert_eq!(clicked("click #4", list(DIALOG), &[cover]), None);
    assert_eq!(clicked("click #4", list(WINDOW), &[cover]), refused);
    // "Save draft", at 140,210, as an item of the window's own list, and
    // behind a list of the dialog.
    let cover = around(140, 210);
    let list = |of: WindowHandle| Some((of, cover));
    assert_eq!(clicked("click #7", list(WINDOW), &[cover]), None);
    assert_eq!(clicked("click #7", list(DIALOG), &[cover]), refused);
}

#[test]
fn the_pointer_jumps_to_an_element_of_a_dialog() {
    let mut fake = fake();
    fake.set_owned(WINDOW, dialog_window(), dialog());
    // As on a desktop where the dialog is on top of its window.
    fake.set_covers(&[]);
    let drive = Drive {
        pointer_speed: 1000,
        ..Drive::default()
    };
    let mut session = session(Mode::Drive).with_person(&drive);
    let (number, _) = session.observe(&mut fake).unwrap();
    let result = session.run(&mut fake, number, &batch("move #7\nclick #4"));
    assert_eq!(stop_code(&result.unwrap()), None);
    let moves = fake
        .received()
        .iter()
        .filter_map(|received| match received {
            Received::Input(InputEvent::PointerMove { x, y }) => Some((*x, *y)),
            Received::Input(_) | Received::Action(..) => None,
        });
    assert_eq!(moves.collect::<Vec<_>>(), [(140, 210), (850, 650)]);
}

#[test]
fn a_dialog_that_cannot_be_read_is_listed_and_its_window_is_still_read() {
    let mut desk = Desk::new(fake());
    desk.fake.set_owned(WINDOW, dialog_window(), dialog());
    desk.unread = Some(DIALOG);
    let mut session = session(Mode::Drive);
    let (number, snapshot) = session.observe(&mut desk).unwrap();
    let view = snapshot.view(&Filter::default(), &Limits::default());
    let shown = view.unwrap().to_text();
    let lines: Vec<&str> = shown.lines().collect();
    let head = ["dialog in front of the window:", "#1 dialog disabled"];
    assert_eq!(lines[..2], head, "{shown}");
    assert_eq!(lines[2], "the window behind it:", "{shown}");
    assert_eq!(snapshot.elements().len(), 2 + tree().children.len());
    let result = session.run(&mut desk, number, &batch("click #1")).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef));
}
