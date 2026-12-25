//! Held keys and buttons are released on every exit path.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use super::fixtures::{fake, run, stop_code};
use crate::actions::{Button, Key};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, InputKey, Modifier, Platform, RawElement,
    Window, WindowHandle,
};

/// A fake whose input goes wrong after `good` events went through, for
/// `faults` calls in a row.
pub(super) struct Flaky {
    fake: FakePlatform,
    good: usize,
    pub(super) faults: usize,
    pub(super) panics: bool,
}

impl Flaky {
    pub(super) fn after(good: usize) -> Self {
        Self {
            fake: fake(),
            good,
            faults: 1,
            panics: false,
        }
    }

    /// The input events that reached the desktop.
    pub(super) fn posted(&self) -> Vec<InputEvent> {
        self.fake
            .received()
            .iter()
            .map(|received| match received {
                Received::Input(event) => event.clone(),
                Received::Action(..) => panic!("these tests post input only"),
            })
            .collect()
    }
}

impl Platform for Flaky {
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
        // The count of events that went through stays at `good` while
        // calls fail, so `faults` says how many of them do.
        if self.fake.received().len() == self.good && self.faults > 0 {
            self.faults -= 1;
            assert!(!self.panics, "the OS call blew up");
            self.fake
                .fail_next(Error::new(ErrorCode::Io, "the OS said no"));
        }
        self.fake.input(event)
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.fake.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)
    }
}

const CTRL: InputKey = InputKey::Modifier(Modifier::Ctrl);
const A: InputKey = InputKey::Key(Key::Char('a'));
const MOVE: InputEvent = InputEvent::PointerMove { x: 140, y: 210 };
const LEFT_DOWN: InputEvent = InputEvent::ButtonDown(Button::Left);
const LEFT_UP: InputEvent = InputEvent::ButtonUp(Button::Left);

#[test]
fn an_error_between_a_down_and_its_up_releases_the_button_and_the_key() {
    // move, ctrl down, button down, then the button's release fails.
    let mut flaky = Flaky::after(3);
    let result = run(Mode::Drive, &mut flaky, "click #2 ctrl\nclick #2");

    assert_eq!(stop_code(&result), Some(ErrorCode::Io));
    assert_eq!((result.done, result.dropped), (0, 1));
    assert_eq!(
        flaky.posted(),
        [
            MOVE,
            InputEvent::KeyDown(CTRL),
            LEFT_DOWN,
            // The guard tries the failed release again, then the key.
            LEFT_UP,
            InputEvent::KeyUp(CTRL),
        ]
    );
}

#[test]
fn a_release_that_fails_on_the_way_out_does_not_drop_the_ones_after_it() {
    // move, ctrl down, button down; the button's release fails, and fails
    // again when the guard retries it. Ctrl is still let go.
    let mut flaky = Flaky::after(3);
    flaky.faults = 2;
    let result = run(Mode::Drive, &mut flaky, "click #2 ctrl");

    assert_eq!(stop_code(&result), Some(ErrorCode::Io));
    assert_eq!(
        flaky.posted(),
        [
            MOVE,
            InputEvent::KeyDown(CTRL),
            LEFT_DOWN,
            InputEvent::KeyUp(CTRL),
        ]
    );
}

#[test]
fn an_error_on_a_press_releases_it_and_everything_under_it() {
    // move, ctrl down, then the button press fails.
    let mut flaky = Flaky::after(2);
    let result = run(Mode::Drive, &mut flaky, "click #2 ctrl");

    assert_eq!(stop_code(&result), Some(ErrorCode::Io));
    assert_eq!(
        flaky.posted(),
        [
            MOVE,
            InputEvent::KeyDown(CTRL),
            // The press may have been half-made, so it is released too.
            LEFT_UP,
            InputEvent::KeyUp(CTRL),
        ]
    );
}

#[test]
fn an_error_in_the_middle_of_a_drag_lets_the_button_go() {
    // move, button down, then the move to the far end fails.
    let mut flaky = Flaky::after(2);
    let result = run(Mode::Drive, &mut flaky, "drag #2 #6");

    assert_eq!(stop_code(&result), Some(ErrorCode::Io));
    assert_eq!(flaky.posted(), [MOVE, LEFT_DOWN, LEFT_UP]);
}

#[test]
fn an_error_in_the_middle_of_a_key_line_lets_every_key_go() {
    // ctrl down, a down, a up, then the second press of `a` fails.
    let mut flaky = Flaky::after(3);
    let result = run(Mode::Drive, &mut flaky, "key ctrl+a*3");

    assert_eq!(stop_code(&result), Some(ErrorCode::Io));
    assert_eq!(
        flaky.posted(),
        [
            InputEvent::KeyDown(CTRL),
            InputEvent::KeyDown(A),
            InputEvent::KeyUp(A),
            InputEvent::KeyUp(A),
            InputEvent::KeyUp(CTRL),
        ]
    );
}

#[test]
fn a_panic_between_a_down_and_its_up_releases_the_button_and_the_key() {
    let mut flaky = Flaky::after(3);
    flaky.panics = true;

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        run(Mode::Drive, &mut flaky, "click #2 ctrl")
    }));
    assert!(outcome.is_err(), "the panic reaches the caller");
    assert_eq!(
        flaky.posted(),
        [
            MOVE,
            InputEvent::KeyDown(CTRL),
            LEFT_DOWN,
            LEFT_UP,
            InputEvent::KeyUp(CTRL),
        ]
    );
}

#[test]
fn a_line_that_ends_well_leaves_nothing_to_release() {
    // No fault before the line ends: the guard posts nothing of its own.
    let mut flaky = Flaky::after(usize::MAX);
    let result = run(Mode::Drive, &mut flaky, "click #2 ctrl");

    assert_eq!(result.stopped, None);
    assert_eq!(
        flaky.posted(),
        [
            MOVE,
            InputEvent::KeyDown(CTRL),
            LEFT_DOWN,
            LEFT_UP,
            InputEvent::KeyUp(CTRL),
        ]
    );
}
