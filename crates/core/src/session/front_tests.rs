//! Drive mode posts only to the session's window, in front, at points
//! inside it.

use std::time::{Duration, Instant};

use super::fixtures::{batch, fake, handle, run, session, window};
use super::window_tests::desk;
use crate::actions::{Button, Key, NamedKey};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::Bounds;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, InputKey, Platform, RawElement, Window,
    WindowHandle,
};

const GONE: &str = "the session's window is gone; observe again";
pub(super) const BEHIND: &str = "the session's window is not in front, and drive mode posts input \
                                  only to the window in front and does not bring it there on its \
                                  own; run `window front` first";

/// The fixture screen with a list of windows scripted apart from it, as
/// when a window changes between a read of its elements and the listing.
/// It counts how often the list is read.
struct Listing {
    fake: FakePlatform,
    listed: Result<Vec<Window>, Error>,
    reads: usize,
    /// After this many reads the window is listed behind another one.
    leaves: Option<usize>,
}

impl Platform for Listing {
    crate::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.reads += 1;
        if self.leaves.is_some_and(|leaves| self.reads > leaves) {
            let behind = Window {
                focused: false,
                ..window()
            };
            return Ok(vec![behind]);
        }
        self.listed.clone()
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
        self.fake.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)
    }
}

/// Observes, then runs `lines` in `mode` while the platform lists `listed`.
/// Returns the error the batch stopped with, and the platform.
fn run_listing(
    mode: Mode,
    listed: Result<Vec<Window>, Error>,
    lines: &str,
) -> (Option<Error>, Listing) {
    let mut platform = Listing {
        fake: fake(),
        listed,
        reads: 0,
        leaves: None,
    };
    // For a `confirm` line; no other line here asks anything.
    platform.fake.answer(Answer::Yes);
    let mut session = session(mode);
    let (number, _) = session.observe(&mut platform).unwrap();
    let result = session.run(&mut platform, number, &batch(lines)).unwrap();
    (result.stopped.map(|stop| stop.error), platform)
}

/// The fixture window, in front, at `(x, y, width, height)`.
fn at(x: i32, y: i32, width: u32, height: u32) -> Result<Vec<Window>, Error> {
    let bounds = Bounds {
        x,
        y,
        width,
        height,
    };
    Ok(vec![Window { bounds, ..window() }])
}

/// Asserts that every one of `lines`, run alone in drive mode, is stopped
/// with `code` and `message` after one look at the windows, with nothing
/// posted.
fn refuses(listed: &Result<Vec<Window>, Error>, lines: &[&str], code: ErrorCode, message: &str) {
    for line in lines {
        let (stopped, platform) = run_listing(Mode::Drive, listed.clone(), line);
        assert_eq!(stopped, Some(Error::new(code, message)), "{line}");
        assert!(platform.fake.received().is_empty(), "{line}");
        assert_eq!(platform.reads, 1, "{line}");
    }
}

/// Every kind of line that posts input: with a point, and with none.
const POSTING: [&str; 6] = [
    "click #2",
    "move #2",
    "drag #2 #6",
    "scroll #6 down",
    r#"type "hi""#,
    "key tab",
];

/// The middle of #2, "Save draft".
const SAVE: (i32, i32) = (140, 210);

fn click_at((x, y): (i32, i32)) -> [Received; 3] {
    [
        Received::Input(InputEvent::PointerMove { x, y }),
        Received::Input(InputEvent::ButtonDown(Button::Left)),
        Received::Input(InputEvent::ButtonUp(Button::Left)),
    ]
}

#[test]
fn a_window_that_is_no_longer_listed_is_a_stale_ref() {
    // Another window is listed; the session looks for its own.
    let other = Window {
        handle: WindowHandle(8),
        ..window()
    };
    refuses(&Ok(vec![other]), &POSTING, ErrorCode::StaleRef, GONE);
    refuses(&Ok(Vec::new()), &POSTING, ErrorCode::StaleRef, GONE);
}

#[test]
fn a_window_that_is_not_in_front_is_refused() {
    let behind = Window {
        focused: false,
        ..window()
    };
    refuses(&Ok(vec![behind]), &POSTING, ErrorCode::Refused, BEHIND);
}

#[test]
fn a_point_outside_the_window_is_refused_by_its_element() {
    // #6 is on the monitor to the left, where this window does not reach.
    let main_monitor = at(0, 0, 800, 600);
    let outside = "#6 lies outside the session's window";
    let lines = ["click #6", "move #6", "scroll #6 down 5", "drag #6 #2"];
    refuses(&main_monitor, &lines, ErrorCode::Refused, outside);
    // A drag that starts inside and ends outside posts none of its events.
    refuses(&main_monitor, &["drag #2 #6"], ErrorCode::Refused, outside);
    // Lines with no point are not held to the window's rectangle.
    for line in [r#"type "hi""#, "key tab"] {
        let (stopped, platform) = run_listing(Mode::Drive, main_monitor.clone(), line);
        assert_eq!(stopped, None, "{line}");
        assert!(!platform.fake.received().is_empty(), "{line}");
    }
}

#[test]
fn the_left_and_top_edges_are_inside_and_the_right_and_bottom_are_not() {
    let (x, y) = SAVE;
    let outside = "#2 lies outside the session's window";
    // The point is the window's top left corner.
    let (stopped, platform) = run_listing(Mode::Drive, at(x, y, 10, 10), "click #2");
    assert_eq!(stopped, None);
    assert_eq!(platform.fake.received(), click_at(SAVE));
    // The last point inside: one short of the right and bottom edges.
    let (stopped, platform) = run_listing(Mode::Drive, at(x - 99, y - 99, 100, 100), "click #2");
    assert_eq!(stopped, None);
    assert_eq!(platform.fake.received(), click_at(SAVE));
    // On the right edge, at `x + width`, then on the bottom one.
    let right = at(x - 100, y - 50, 100, 100);
    refuses(&right, &["click #2"], ErrorCode::Refused, outside);
    let bottom = at(x - 50, y - 100, 100, 100);
    refuses(&bottom, &["click #2"], ErrorCode::Refused, outside);
    // One point left of the window, then one above it.
    let left = at(x + 1, y, 10, 10);
    refuses(&left, &["click #2"], ErrorCode::Refused, outside);
    let above = at(x, y + 1, 10, 10);
    refuses(&above, &["click #2"], ErrorCode::Refused, outside);
}

#[test]
fn a_window_with_no_width_or_no_height_holds_no_point() {
    let (x, y) = SAVE;
    let outside = "#2 lies outside the session's window";
    for flat in [at(x, y, 0, 50), at(x, y, 50, 0), at(x, y, 0, 0)] {
        refuses(&flat, &["click #2", "move #2"], ErrorCode::Refused, outside);
        // A line with no point still needs only the window in front.
        let (stopped, _) = run_listing(Mode::Drive, flat, "key tab");
        assert_eq!(stopped, None);
    }
}

#[test]
fn a_window_in_front_takes_a_click_inside_it_and_a_key() {
    let (stopped, platform) = run_listing(Mode::Drive, Ok(vec![window()]), "click #2\nkey tab");
    assert_eq!(stopped, None);
    let tab = InputKey::Key(Key::Named(NamedKey::Tab));
    let mut posted = click_at(SAVE).to_vec();
    posted.push(Received::Input(InputEvent::KeyDown(tab)));
    posted.push(Received::Input(InputEvent::KeyUp(tab)));
    assert_eq!(platform.fake.received(), posted);
    assert_eq!(platform.reads, 5, "one look before each event");
}

#[test]
fn a_window_that_leaves_the_front_midway_gets_none_of_the_rest() {
    // The person brings another window forward after two characters.
    let mut platform = Listing {
        fake: fake(),
        listed: Ok(vec![window()]),
        reads: 0,
        leaves: Some(2),
    };
    let mut session = session(Mode::Drive);
    let (number, _) = session.observe(&mut platform).unwrap();
    let lines = batch("type \"hello\"\nkey tab");
    let result = session.run(&mut platform, number, &lines).unwrap();
    let stopped = result.stopped.map(|stop| stop.error);
    let said = format!("the first 2 of the 5 characters were posted, and then: {BEHIND}");
    assert_eq!(stopped, Some(Error::new(ErrorCode::Refused, said)));
    assert_eq!(result.done, 0);
    let typed = |text: &str| Received::Input(InputEvent::Text(text.to_owned()));
    assert_eq!(platform.fake.received(), [typed("h"), typed("e")]);
    assert_eq!(platform.reads, 3, "the third look saw it gone");
}

#[test]
fn a_listing_that_fails_refuses_the_line_with_its_error() {
    let error = Error::new(ErrorCode::PermissionMissing, "accessibility is not granted");
    for line in POSTING {
        let (stopped, platform) = run_listing(Mode::Drive, Err(error.clone()), line);
        assert_eq!(stopped, Some(error.clone()), "{line}");
        assert!(platform.fake.received().is_empty(), "{line}");
    }
}

#[test]
fn a_drive_line_that_posts_no_input_does_not_look_at_the_windows() {
    // No window is listed, and these lines run all the same.
    let lines = "wait 5\nfocus #4\nset #4 \"Sam\"\nconfirm \"Go on?\"";
    let (stopped, platform) = run_listing(Mode::Drive, Ok(Vec::new()), lines);
    assert_eq!(stopped, None);
    assert_eq!(platform.reads, 0);
    assert_eq!(
        platform.fake.received(),
        [
            Received::Action(handle(4), ElementAction::Focus),
            Received::Action(handle(4), ElementAction::SetValue("Sam".to_owned())),
        ]
    );
}

#[test]
fn background_and_dry_run_do_not_look_at_the_windows() {
    // Nothing is listed: a look would stop the first line.
    let lines = "click #2\nscroll #6 down\nset #4 \"Sam\"\nwait 5";
    let (stopped, platform) = run_listing(Mode::Background, Ok(Vec::new()), lines);
    assert_eq!(stopped, None);
    assert_eq!(platform.reads, 0);
    assert_eq!(platform.fake.received().len(), 3);

    let every_kind = format!("{}\n{lines}", POSTING.join("\n"));
    let (stopped, platform) = run_listing(Mode::DryRun, Ok(Vec::new()), &every_kind);
    assert_eq!(stopped, None);
    assert_eq!(platform.reads, 0);
    assert!(platform.fake.received().is_empty());
}

#[test]
fn the_look_comes_after_the_layout_and_after_the_stop_key() {
    // #7 has no place on screen, and a scroll that names none has none to
    // hold to the window: the line stops before the windows are read.
    for line in ["click #7", "scroll up"] {
        let (stopped, platform) = run_listing(Mode::Drive, Ok(Vec::new()), line);
        let code = stopped.map(|error| error.code);
        assert_eq!(code, Some(ErrorCode::Refused), "{line}");
        assert_eq!(platform.reads, 0, "{line}");
    }

    // The person stops the session while the line is checked: the second
    // look at the stop key sees it, and the windows are not read.
    let mut platform = Listing {
        fake: fake(),
        listed: Ok(vec![window()]),
        reads: 0,
        leaves: None,
    };
    let mut session = session(Mode::Drive);
    let (number, _) = session.observe(&mut platform).unwrap();
    let now = Instant::now();
    platform.fake.press(&[]);
    platform.fake.press(&[now, now]);
    let result = session
        .run(&mut platform, number, &batch("click #2"))
        .unwrap();
    assert!(session.stopped());
    assert_eq!(result.done, 0);
    assert_eq!(platform.reads, 0);
    assert!(platform.fake.received().is_empty());
}

/// Where the platform says that a minimized window may come back in front,
/// `window restore` of one is refused (`window_restore_tests`), so a line
/// that posts input is not sent there: its refusal names `window front`
/// alone.
#[test]
fn a_minimized_window_is_sent_to_window_front_alone_where_a_restore_is_refused() {
    for line in POSTING {
        let mut fake = desk(true);
        fake.set_restore_takes_front(true);
        let lines = format!("window minimize\n{line}");
        let result = run(Mode::Drive, &mut fake, &lines);
        let stop = result.stopped.expect("the second line stops");
        assert_eq!((result.done, stop.line), (1, 2), "{line}");
        assert_eq!(
            stop.error,
            Error::new(
                ErrorCode::Refused,
                "the session's window is minimized, and drive mode posts input only to the \
                 window in front and does not bring it there on its own; run `window front` \
                 first, which brings a minimized window back here"
            ),
            "{line}"
        );
        assert!(fake.received().is_empty(), "{line} posted input");
    }
}
