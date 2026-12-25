//! The Windows platform as the session of these tests sees it, with two
//! answers of the test's own, so that nothing comes onto the person's
//! screen: whether the person is shown the agent's own desktop, for which
//! the real platform needs its watch window there, and what they answer to
//! a question, which would open a window in front of them.

use std::time::{Duration, Instant};

use offhand_core::actions::{Key, WindowChange};
use offhand_core::error::Error;
use offhand_core::perception::Bounds;
use offhand_core::platform::{
    Answer, CaptureTarget, Captured, ElementAction, ElementHandle, InputEvent, Menu, OpenTarget,
    Placed, Platform, Posted, RawElement, Window, WindowHandle,
};
use offhand_windows::WindowsPlatform;

pub struct Unseen {
    pub platform: WindowsPlatform,
    /// How many more times the person is said to be shown the desktop.
    pub shown: usize,
    /// What a question is answered with, and the questions asked.
    pub answer: Answer,
    pub asked: Vec<String>,
}

impl Unseen {
    pub fn new(platform: WindowsPlatform) -> Self {
        Self {
            platform,
            shown: usize::MAX,
            answer: Answer::No,
            asked: Vec::new(),
        }
    }
}

impl Platform for Unseen {
    offhand_core::lacks!(apps, displays, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.platform.windows()
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.platform.snapshot(window)
    }

    fn moved(&mut self, window: WindowHandle) -> Result<Option<bool>, Error> {
        self.platform.moved(window)
    }

    fn owned(&mut self, window: WindowHandle) -> Result<Vec<WindowHandle>, Error> {
        self.platform.owned(window)
    }

    fn menu(&mut self, window: WindowHandle) -> Result<Menu, Error> {
        self.platform.menu(window)
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.platform.focused(window)
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        self.platform.element(element)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.platform.act(element, action)
    }

    /// There it answers `unsupported`: real input is the person's.
    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.platform.input(event)
    }

    fn confirm(&mut self, question: &str, _: Duration) -> Result<Answer, Error> {
        self.asked.push(question.to_owned());
        Ok(self.answer)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.platform.presses(key)
    }

    fn capture(&mut self, target: CaptureTarget) -> Result<Captured, Error> {
        self.platform.capture(target)
    }

    fn open(&mut self, target: &OpenTarget, names: usize) -> Result<(), Error> {
        self.platform.open(target, names)
    }

    fn pictured(&mut self, window: WindowHandle, whole: Bounds) -> Bounds {
        self.platform.pictured(window, whole)
    }

    fn shows_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.platform.shows_at(window, x, y)
    }

    fn element_at(
        &mut self,
        window: WindowHandle,
        x: i32,
        y: i32,
    ) -> Result<Option<RawElement>, Error> {
        self.platform.element_at(window, x, y)
    }

    fn shown_to_person(&mut self) -> bool {
        let shown = self.shown > 0;
        self.shown = self.shown.saturating_sub(1);
        shown
    }

    fn post(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        self.platform.post(window, what)
    }

    fn page(&mut self, window: WindowHandle, of: ElementHandle) -> Result<Option<String>, Error> {
        self.platform.page(window, of)
    }

    fn window(&mut self, window: WindowHandle, to: Option<WindowChange>) -> Result<Placed, Error> {
        self.platform.window(window, to)
    }

    fn restore_takes_front(&mut self) -> bool {
        self.platform.restore_takes_front()
    }
}
