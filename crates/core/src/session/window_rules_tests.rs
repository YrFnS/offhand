//! Rules of `window` lines that no other test pins down: the stop key is
//! looked at before each event of the key `window front` may press, drive
//! mode reads each of the other five lines back, and a resize is judged
//! where the window is.

use super::fixtures::{WINDOW, batch, tree, window};
use super::stop_key_tests::{is_stopped_at, moments, quiet};
use super::window::FRONT_TAP;
use super::window_front_tests::observed_tapping;
use super::window_tests::{desk, observed};
use crate::actions::WindowChange;
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Bounds;
use crate::platform::fake::{FakePlatform, FrontRule, Received};
use crate::platform::{InputEvent, Platform, Window};

const DOWN: Received = Received::Input(InputEvent::KeyDown(FRONT_TAP));
const UP: Received = Received::Input(InputEvent::KeyUp(FRONT_TAP));

/// The stop key, pressed before the key goes down or before it comes up,
/// ends the line there: what went down is let go, and the desktop is not
/// asked a second time.
#[test]
fn the_stop_key_is_looked_at_before_each_event_of_the_key() {
    let cases: [(usize, &[Received]); 2] = [(0, &[]), (1, &[DOWN, UP])];
    for (events, posted) in cases {
        let mut fake = desk(false);
        fake.set_front_rule(FrontRule::AfterInput);
        let (mut session, number) = observed_tapping(&mut fake);
        // The line's two looks, then one before each event it posts.
        quiet(&mut fake, 2 + events);
        fake.press(&moments([0, 1]));
        let result = session.run(&mut fake, number, &batch("window front"));
        let result = result.expect("the batch is taken");
        is_stopped_at(&result, 1);
        assert_eq!(fake.received(), posted, "stopped before event {events}");
        let asked = [(WINDOW, WindowChange::Front)];
        assert_eq!(fake.window_changes(), asked, "before event {events}");
        assert!(!fake.windows().expect("the fake lists")[0].focused);
    }
}

/// An app that takes no change: drive mode reads each line back and says
/// `refused`, as background mode does on the agent's own desktop.
#[test]
fn drive_mode_reads_back_move_resize_minimize_maximize_and_restore() {
    let lines = [
        ("window move 10,20", None),
        ("window resize 800x500", None),
        ("window minimize", None),
        ("window maximize", None),
        ("window restore", Some("window maximize")),
    ];
    for (line, before) in lines {
        let mut fake = desk(true);
        let (mut session, number) = observed(Mode::Drive, Desktop::Person, &mut fake);
        if let Some(before) = before {
            let result = session.run(&mut fake, number, &batch(before));
            assert_eq!(result.expect("the batch is taken").stopped, None);
        }
        fake.set_stuck(true);
        let result = session.run(&mut fake, number, &batch(line));
        let stop = result.expect("the batch is taken").stopped;
        let stop = stop.unwrap_or_else(|| panic!("{line} reads as asked though nothing changed"));
        assert_eq!(stop.error.code, ErrorCode::Refused, "{line}");
        let said = format!("`{line}` was asked for and the window does not read so: it is ");
        assert!(stop.error.message.starts_with(&said), "{}", stop.error);
        assert!(stop.error.message.ends_with("observe again"), "{line}");
        assert_eq!(
            fake.window_changes().last().map(|(of, _)| *of),
            Some(WINDOW)
        );
        assert!(fake.received().is_empty(), "{line} posted input");
    }
}

/// A window with 20 screen points of it on the main display, at its right
/// edge: a resize keeps that place, so a window of 100 by 100 there would
/// show too little, though the same size at the top left of the display
/// would show whole. With 120 screen points on it, the same resize runs.
#[test]
fn a_resize_is_judged_at_the_place_the_window_has() {
    let at = |fake: &mut FakePlatform, x: i32| {
        let bounds = Bounds {
            x,
            y: 0,
            width: 1200,
            height: 600,
        };
        let listed = Window {
            bounds,
            focused: true,
            ..window()
        };
        fake.set_window(listed, tree());
    };
    for mode in [Mode::Drive, Mode::Auto, Mode::Background] {
        let desktop = match mode {
            Mode::Auto | Mode::Drive | Mode::DryRun | Mode::Guide => Desktop::Person,
            Mode::Background => Desktop::Own,
        };
        let mut fake = desk(true);
        at(&mut fake, 1900);
        let (mut session, number) = observed(mode, desktop, &mut fake);
        let result = session.run(&mut fake, number, &batch("window resize 100x100"));
        let stop = result.expect("the batch is taken").stopped;
        let stop = stop.expect("too little of it would show");
        assert_eq!(stop.error.code, ErrorCode::Refused, "{mode:?}");
        assert!(
            stop.error
                .message
                .contains("leave the window at 1900,0, 100 by 100"),
            "{mode:?}: {}",
            stop.error
        );
        assert!(fake.window_changes().is_empty(), "{mode:?}");

        let mut fake = desk(true);
        at(&mut fake, 1800);
        let (mut session, number) = observed(mode, desktop, &mut fake);
        let result = session.run(&mut fake, number, &batch("window resize 100x100"));
        assert_eq!(
            result.expect("the batch is taken").stopped,
            None,
            "{mode:?}"
        );
        let now = fake.windows().expect("the fake lists")[0].bounds;
        assert_eq!((now.x, now.width, now.height), (1800, 100, 100), "{mode:?}");
    }
}
