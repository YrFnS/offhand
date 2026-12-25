//! `window` lines on the scripted desktop: which mode runs which line and
//! where, what the gate says, and what is read back.

use std::time::{Duration, Instant};

use super::fixtures::{WINDOW, batch, fake, rules, session, stop_code, tree, window};
use super::point_fixtures::picture;
use super::{BatchResult, Session};
use crate::actions::{Key, WindowChange, parse_line};
use crate::config::{Actions, Limits};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Element, Role};
use crate::platform::fake::FakePlatform;
use crate::platform::{
    Answer, Display, ElementAction, ElementHandle, InputEvent, Platform, RawElement, Window,
    WindowHandle,
};
use crate::safety::{Decision, check};

pub(super) const MOVE: WindowChange = WindowChange::Move { x: 10, y: 20 };
pub(super) const RESIZE: WindowChange = WindowChange::Resize {
    width: 800,
    height: 500,
};
/// One line for each change a `window` line can ask for.
pub(super) const LINES: [(&str, WindowChange); 6] = [
    ("window front", WindowChange::Front),
    ("window move 10,20", MOVE),
    ("window resize 800x500", RESIZE),
    ("window minimize", WindowChange::Minimize),
    ("window maximize", WindowChange::Maximize),
    ("window restore", WindowChange::Restore),
];

/// The fixture screen on two displays of 1920 by 1080, the main one and
/// one to its left, with the fixture window in front or behind another.
pub(super) fn desk(in_front: bool) -> FakePlatform {
    let display = |number, x| Display {
        number,
        bounds: Bounds {
            x,
            y: 0,
            width: 1920,
            height: 1080,
        },
        scale_percent: 100,
        primary: x == 0,
    };
    let mut fake = fake();
    fake.set_displays(vec![display(1, 0), display(2, -1920)]);
    let listed = Window {
        focused: in_front,
        ..window()
    };
    fake.set_window(listed, tree());
    fake
}

/// A session in `mode` on `desktop` that has observed the fixture window
/// and sent a picture of it, and the snapshot's number.
pub(super) fn observed(mode: Mode, desktop: Desktop, fake: &mut FakePlatform) -> (Session, u64) {
    let session = session(mode).on_desktop(desktop);
    let mut session = session.expect("the mode takes the desktop");
    let (number, _) = session.observe(fake).expect("the fake has the window");
    session.pictured(picture(1200, 600));
    (session, number)
}

fn run(mode: Mode, desktop: Desktop, fake: &mut FakePlatform, lines: &str) -> BatchResult {
    let (mut session, number) = observed(mode, desktop, fake);
    session.run(fake, number, &batch(lines)).unwrap()
}

/// The error `lines` stopped with on the agent's own desktop.
fn refused_there(fake: &mut FakePlatform, lines: &str) -> Error {
    let result = run(Mode::Background, Desktop::Own, fake, lines);
    result.stopped.expect("the batch stops").error
}

fn listed(fake: &mut FakePlatform) -> Window {
    fake.windows().expect("the fake lists").remove(0)
}

fn at(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn each_mode_and_desktop_answers_each_line_as_the_module_says() {
    let cells = [
        (Mode::DryRun, Desktop::Person),
        (Mode::Background, Desktop::Person),
        (Mode::Background, Desktop::Own),
        (Mode::Auto, Desktop::Person),
        (Mode::Drive, Desktop::Person),
    ];
    for (mode, desktop) in cells {
        for (line, change) in LINES {
            let mut fake = desk(false);
            let result = run(mode, desktop, &mut fake, line);
            let front = change == WindowChange::Front;
            // The window is behind, where drive mode maximizes nothing.
            let maximize = change == WindowChange::Maximize;
            let (code, asked) = match (mode, desktop) {
                (Mode::DryRun | Mode::Guide, _) => (None, false),
                (Mode::Background, Desktop::Person) => (Some(ErrorCode::NeedsDrive), false),
                (Mode::Background, Desktop::Own) if front => (Some(ErrorCode::Unsupported), false),
                (Mode::Auto | Mode::Drive, _) if maximize => (Some(ErrorCode::Refused), false),
                (Mode::Background, Desktop::Own) | (Mode::Auto | Mode::Drive, _) => (None, true),
            };
            assert_eq!(stop_code(&result), code, "{mode:?} {desktop:?}: {line}");
            let changes = fake.window_changes();
            let expected: &[_] = if asked { &[(WINDOW, change)] } else { &[] };
            assert_eq!(changes, expected, "{mode:?} {desktop:?}: {line}");
            // The gate stops none of them, and none posts input.
            assert!(fake.asked().is_empty(), "{mode:?} {desktop:?}: {line}");
            assert!(fake.received().is_empty(), "{mode:?} {desktop:?}: {line}");
            assert!(fake.posted().is_empty(), "{mode:?} {desktop:?}: {line}");
        }
    }
}

#[test]
fn background_mode_says_why_it_leaves_the_persons_screen_alone() {
    let stopped = |line| {
        let result = run(Mode::Background, Desktop::Person, &mut desk(false), line);
        result.stopped.expect("the line stops").error.message
    };
    assert_eq!(
        stopped("window front"),
        "background mode cannot do this: `window front` takes the window in front and the \
         keyboard"
    );
    for (line, _) in &LINES[1..] {
        assert_eq!(
            stopped(line),
            "background mode cannot do this: a `window` line changes what the person sees on \
             their desktop"
        );
    }
    let nothing = refused_there(&mut desk(false), "window front");
    assert!(
        nothing.message.contains("no window is in front"),
        "{nothing}"
    );
}

#[test]
fn the_gate_allows_every_window_line_whatever_the_screen_holds() {
    let mut risky = RawElement::new(ElementHandle(1), Role::Button, "Delete");
    risky.state.password = true;
    let risky = Element::read(1, 0, risky);
    for (line, change) in LINES {
        let command = parse_line(line).expect("the line parses");
        assert_eq!(command.to_string(), line);
        assert_eq!(command, crate::actions::Command::Window { change });
        assert_eq!(check(&command, None, None, &rules()), Decision::Allow);
        let judged = check(&command, Some(&risky), Some(&risky), &rules());
        assert_eq!(judged, Decision::Allow, "{line}");
    }
}

#[test]
fn each_change_is_read_back_from_the_window() {
    for (mode, desktop) in [
        (Mode::Background, Desktop::Own),
        (Mode::Auto, Desktop::Person),
        (Mode::Drive, Desktop::Person),
    ] {
        // On the person's desktop a window is maximized only in front.
        let mut fake = desk(desktop == Desktop::Person);
        let (mut session, number) = observed(mode, desktop, &mut fake);
        let mut ran = |fake: &mut FakePlatform, lines: &str| {
            let result = session.run(fake, number, &batch(lines)).unwrap();
            assert_eq!(result.stopped, None, "{mode:?}: {lines}");
            listed(fake).bounds
        };
        assert_eq!(ran(&mut fake, "window move 10,20"), at(10, 20, 1200, 600));
        let resized = ran(&mut fake, "window resize 800x500");
        assert_eq!(resized, at(10, 20, 800, 500));
        // The fake's maximized window takes the first display.
        let maximized = ran(&mut fake, "window maximize");
        assert_eq!(maximized, at(0, 0, 1920, 1080));
        assert_eq!(ran(&mut fake, "window restore"), at(10, 20, 800, 500));
        ran(
            &mut fake,
            "window minimize\nwindow restore\nwindow move -1900,0",
        );
        assert_eq!(listed(&mut fake).bounds, at(-1900, 0, 800, 500));
    }
}

#[test]
fn a_minimized_or_maximized_window_is_not_moved_or_resized() {
    for (fold, word) in [("minimize", "minimized"), ("maximize", "maximized")] {
        for (change, verb) in [("move 10,20", "moved"), ("resize 800x500", "resized")] {
            let mut fake = desk(false);
            let lines = format!("window {fold}\nwindow {change}");
            let result = run(Mode::Background, Desktop::Own, &mut fake, &lines);
            let stop = result.stopped.expect("the second line stops");
            assert_eq!((result.done, stop.line), (1, 2), "{lines}");
            assert_eq!(stop.error.code, ErrorCode::Refused);
            assert_eq!(
                stop.error.message,
                format!(
                    "the session's window is {word}, and a window is {verb} only while it is \
                     not; run `window restore` first. Nothing was changed"
                )
            );
            // Only the first line was asked of the desktop.
            assert_eq!(fake.window_changes().len(), 1, "{lines}");
        }
    }
}

#[test]
fn a_size_the_app_does_not_take_is_refused_with_what_the_window_is() {
    // An app with a least size takes part of the change.
    let mut fake = desk(false);
    fake.set_size_limits((300, 200), (u32::MAX, u32::MAX));
    let least = refused_there(&mut fake, "window resize 100x100");
    assert_eq!(least.code, ErrorCode::Refused);
    assert_eq!(
        least.message,
        "`window resize 100x100` was asked for and the window does not read so: it is neither \
         minimized nor maximized, at -400,0, 300 by 200, and not in front. Its app or the \
         system took none of the change, or a part of it, as an app does that holds its window \
         to a size. The request cannot be taken back, and one that hangs or is busy may still do \
         it later; observe again"
    );
    assert_eq!(listed(&mut fake).bounds, at(-400, 0, 300, 200));

    // A window of one size takes none of it.
    let mut fake = desk(true);
    fake.set_size_limits((1200, 600), (1200, 600));
    let fixed = refused_there(&mut fake, "window resize 800x500");
    assert_eq!(fixed.code, ErrorCode::Refused);
    assert!(
        fixed.message.contains("1200 by 600, and in front"),
        "{fixed}"
    );
    assert_eq!(fake.window_changes(), [(WINDOW, RESIZE)]);
}

#[test]
fn a_window_is_held_to_a_visible_part_of_a_display() {
    // The window is 1200 by 600, and 64 screen points of it must show.
    let cases = [
        ("window move 1856,0", None),
        ("window move 1857,0", Some("on any display")),
        ("window move 0,1016", None),
        ("window move 0,1017", Some("on any display")),
        ("window move -3056,0", None),
        ("window move -3057,0", Some("on any display")),
        ("window move 30000,30000", Some("on any display")),
        ("window move -2147483648,2147483647", Some("on any display")),
        ("window resize 64x64", None),
        ("window resize 3840x1080", None),
        ("window resize 3841x1080", Some("larger than the displays")),
        ("window resize 1200x1081", Some("larger than the displays")),
        ("window resize 4294967295x4294967295", Some("3840 by 1080")),
    ];
    for (line, why) in cases {
        let mut fake = desk(false);
        let result = run(Mode::Background, Desktop::Own, &mut fake, line);
        let was = listed(&mut fake).bounds;
        match (why, result.stopped) {
            (None, None) => assert_eq!(fake.window_changes().len(), 1, "{line}"),
            (Some(why), Some(stop)) => {
                assert_eq!(stop.error.code, ErrorCode::Refused, "{line}");
                assert!(stop.error.message.contains(why), "{line}: {}", stop.error);
                assert!(stop.error.message.ends_with("Nothing was changed"));
                // Refused, never cut to fit: nothing was asked.
                assert!(fake.window_changes().is_empty(), "{line}");
                assert_eq!(was, window().bounds, "{line}");
            }
            (why, stopped) => panic!("{line}: expected {why:?}, got {stopped:?}"),
        }
    }
    // A desktop that lists no display holds no window to one.
    let none = refused_there(&mut fake(), "window move 0,0");
    assert_eq!(none.code, ErrorCode::Refused);
    assert!(none.message.contains("the desktop lists none"), "{none}");
}

/// The drive rule holds: input goes only to the window in front, and a
/// window that a line minimized is not.
#[test]
fn after_window_minimize_the_next_drive_line_is_refused_as_not_in_front() {
    for line in ["click #2", "key enter", "type \"x\"", "move #2"] {
        let mut fake = desk(true);
        let lines = format!("window minimize\n{line}");
        let result = run(Mode::Drive, Desktop::Person, &mut fake, &lines);
        let stop = result.stopped.expect("the second line stops");
        assert_eq!((result.done, stop.line), (1, 2), "{line}");
        assert_eq!(stop.error.code, ErrorCode::Refused, "{line}");
        assert_eq!(
            stop.error.message,
            "the session's window is minimized, and drive mode posts input only to the window \
             in front and does not bring it there on its own; run `window restore` and then \
             `window front` first"
        );
        assert!(fake.received().is_empty(), "{line} posted input");
    }
}

#[test]
fn a_session_with_no_window_and_a_window_that_is_gone_are_stale() {
    let actions = Actions { scroll_amount: 3 };
    let session = Session::unbound(Mode::Background, rules(), Limits::default(), actions);
    let mut session = session.on_desktop(Desktop::Own).unwrap();
    let mut fake = FakePlatform::new();
    let result = session.run(&mut fake, 0, &batch("window minimize"));
    let stop = result.unwrap().stopped.expect("it has no window");
    assert_eq!(stop.error.code, ErrorCode::StaleRef);
    assert!(stop.error.message.contains("no window yet"), "{stop:?}");

    // The fake knows no window by the handle the session was made with.
    let mut session = session_on(Desktop::Own);
    let result = session.run(&mut fake, 0, &batch("window restore"));
    assert_eq!(stop_code(&result.unwrap()), Some(ErrorCode::StaleRef));
    assert!(fake.window_changes().is_empty());
}

fn session_on(desktop: Desktop) -> Session {
    let session = session(Mode::Background).on_desktop(desktop);
    session.expect("background mode takes the desktop")
}

/// A platform that has the trait's own body for `window`, as one for
/// another system has until it builds the changes.
pub(super) struct Unbuilt(pub(super) FakePlatform);

impl Platform for Unbuilt {
    crate::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.0.windows()
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.0.snapshot(window)
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.0.focused(window)
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        self.0.element(element)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.0.act(element, action)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.0.input(event)
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.0.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.0.presses(key)
    }
}

#[test]
fn a_platform_that_changes_no_window_answers_unsupported() {
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        let desktop = match mode {
            Mode::Background => Desktop::Own,
            Mode::DryRun | Mode::Guide | Mode::Auto | Mode::Drive => Desktop::Person,
        };
        for (line, _) in LINES {
            let mut platform = Unbuilt(desk(false));
            let mut session = session(mode).on_desktop(desktop).unwrap();
            let (number, _) = session.observe(&mut platform).unwrap();
            let result = session.run(&mut platform, number, &batch(line)).unwrap();
            assert_eq!(stop_code(&result), Some(ErrorCode::Unsupported), "{line}");
            assert!(platform.0.received().is_empty(), "{line} posted input");
        }
    }
}
