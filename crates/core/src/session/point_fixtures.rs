//! What the tests of a point share: a picture of the fixture window, and
//! a screen that changes when a test says so.

use std::time::{Duration, Instant};

use super::fixtures::{batch, fake, session, show, window};
use super::{BatchResult, Session};
use crate::actions::{Button, Key};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Shown};
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, Menu, Platform, Posted, RawElement, Window,
    WindowHandle,
};

pub(super) const LEFT_DOWN: Received = Received::Input(InputEvent::ButtonDown(Button::Left));
pub(super) const LEFT_UP: Received = Received::Input(InputEvent::ButtonUp(Button::Left));

pub(super) fn to(x: i32, y: i32) -> Received {
    Received::Input(InputEvent::PointerMove { x, y })
}

/// The fixture window, in front, at `(x, y, width, height)`.
pub(super) fn window_at(x: i32, y: i32, width: u32, height: u32) -> Window {
    let bounds = Bounds {
        x,
        y,
        width,
        height,
    };
    Window { bounds, ..window() }
}

/// What a picture of the fixture window shows when it has `width` by
/// `height` pixels. At 1200 by 600 a pixel is a screen point, and the
/// pixel `x,y` is the screen point `x - 400, y`.
pub(super) fn picture(width: u32, height: u32) -> Shown {
    Shown {
        bounds: window().bounds,
        width,
        height,
    }
}

/// A session that has observed `platform` and sent `shown` with that
/// snapshot, and the snapshot's number.
pub(super) fn pictured(mode: Mode, platform: &mut dyn Platform, shown: Shown) -> (Session, u64) {
    let mut session = session(mode);
    let (number, _) = session.observe(platform).unwrap();
    session.pictured(shown);
    (session, number)
}

/// Observes, sends a picture with a pixel to each screen point, then runs
/// `lines` against that snapshot in a new session.
pub(super) fn run_pictured(mode: Mode, platform: &mut dyn Platform, lines: &str) -> BatchResult {
    let (mut session, number) = pictured(mode, platform, picture(1200, 600));
    session.run(platform, number, &batch(lines)).unwrap()
}

/// A change of the screen.
pub(super) type Change = fn(&mut FakePlatform);

/// The fixture screen, with what a test changes about it.
pub(super) struct Desk {
    pub fake: FakePlatform,
    /// After this many reads of the windows, they are these.
    pub later: Option<(usize, Vec<Window>)>,
    /// True for a desktop that cannot say which element is at a point.
    pub blind: bool,
    /// The window's tree from the moment the person has answered.
    pub next: Option<RawElement>,
    /// The window's tree from the first move of the real pointer on.
    pub hovered: Option<RawElement>,
    /// How often it was asked what is at a point.
    pub asked_at: usize,
    /// So often it says that this is at a point, whatever is there: a browser
    /// guesses while its page is busy.
    pub guesses: Option<(usize, RawElement)>,
    /// What happens while the app says what is at a point.
    pub meanwhile: Option<Change>,
    /// What the app does with each thing posted to it.
    pub answers: Option<Change>,
    /// How many points a picture of a window leaves out along its left, its
    /// right and its bottom edge.
    pub rim: u32,
}

impl Desk {
    pub fn new() -> Self {
        Self {
            fake: fake(),
            later: None,
            blind: false,
            next: None,
            hovered: None,
            asked_at: 0,
            guesses: None,
            meanwhile: None,
            answers: None,
            rim: 0,
        }
    }
}

impl Platform for Desk {
    crate::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        match &mut self.later {
            Some((0, later)) => Ok(later.clone()),
            Some((reads, _)) => {
                *reads -= 1;
                self.fake.windows()
            }
            None => self.fake.windows(),
        }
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
        self.fake.input(event)?;
        let moves = matches!(event, InputEvent::PointerMove { .. });
        if let Some(hovered) = self.hovered.take_if(|_| moves) {
            show(&mut self.fake, hovered);
        }
        Ok(())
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

    fn menu(&mut self, window: WindowHandle) -> Result<Menu, Error> {
        self.fake.menu(window)
    }

    fn pictured(&mut self, _: WindowHandle, whole: Bounds) -> Bounds {
        Bounds {
            x: whole.x + self.rim as i32,
            width: whole.width - 2 * self.rim,
            height: whole.height - self.rim,
            ..whole
        }
    }

    fn shown_to_person(&mut self) -> bool {
        self.fake.shown_to_person()
    }

    fn shows_at(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.fake.shows_at(window, x, y)
    }

    fn post(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        self.fake.post(window, what)?;
        if let Some(happens) = self.answers {
            happens(&mut self.fake);
        }
        Ok(())
    }

    fn element_at(
        &mut self,
        window: WindowHandle,
        x: i32,
        y: i32,
    ) -> Result<Option<RawElement>, Error> {
        self.asked_at += 1;
        if self.blind {
            let cannot_say = "this desktop cannot say which element is at a point";
            return Err(Error::new(ErrorCode::Unsupported, cannot_say));
        }
        if let Some((left @ 1.., guess)) = &mut self.guesses {
            *left -= 1;
            return Ok(Some(guess.clone()));
        }
        let at = self.fake.element_at(window, x, y);
        if let Some(happens) = self.meanwhile {
            happens(&mut self.fake);
        }
        at
    }
}

/// The one plain left click at the screen point (`x`, `y`).
pub(super) const fn click(x: i32, y: i32) -> Posted {
    let (button, double) = (Button::Left, false);
    Posted::Click {
        x,
        y,
        button,
        double,
    }
}
