//! `window front` in drive mode on the scripted desktop: one request with
//! `drive.front_tap` off, the default, and with it on what is posted,
//! that it is let go, and that no answer says "in front" that was not
//! read back. No real desktop has run the line (see `window`).

use std::time::Duration;

use super::fixtures::{WINDOW, batch, stop_code};
use super::pause_tests::{PAUSED, grace};
use super::window::FRONT_TAP;
use super::window_tests::{desk, observed};
use super::{BatchResult, Session, Way};
use crate::actions::{Button, WindowChange};
use crate::config::Drive;
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, FrontRule, Received};
use crate::platform::{InputEvent, InputKey, Modifier, Platform};

const DOWN: Received = Received::Input(InputEvent::KeyDown(FRONT_TAP));
const UP: Received = Received::Input(InputEvent::KeyUp(FRONT_TAP));
const FRONT: (crate::platform::WindowHandle, WindowChange) = (WINDOW, WindowChange::Front);

/// A desktop that answers a request for the front by `rule`, with the
/// fixture window behind another one.
fn behind(rule: FrontRule) -> FakePlatform {
    let mut fake = desk(false);
    fake.set_front_rule(rule);
    fake
}

/// The `[drive]` settings with `front_tap` on.
pub(super) fn tapping() -> Drive {
    Drive {
        front_tap: true,
        ..Drive::default()
    }
}

/// A drive session that has observed, with `front_tap` on.
pub(super) fn observed_tapping(fake: &mut FakePlatform) -> (Session, u64) {
    let (session, number) = observed(Mode::Drive, Desktop::Person, fake);
    (session.with_person(&tapping()), number)
}

/// Runs `lines` in drive mode, with the default settings.
fn drive(fake: &mut FakePlatform, lines: &str) -> BatchResult {
    let (mut session, number) = observed(Mode::Drive, Desktop::Person, fake);
    session.run(fake, number, &batch(lines)).unwrap()
}

/// Runs `lines` in drive mode with `front_tap` on.
fn tap(fake: &mut FakePlatform, lines: &str) -> BatchResult {
    let (mut session, number) = observed_tapping(fake);
    session.run(fake, number, &batch(lines)).unwrap()
}

fn in_front(fake: &mut FakePlatform) -> bool {
    fake.windows().expect("the fake lists")[0].focused
}

/// Every key that went down came up again, in the order posted.
fn nothing_stays_down(fake: &FakePlatform) {
    let mut down = 0_i32;
    for received in fake.received() {
        match received {
            Received::Input(InputEvent::KeyDown(_)) => down += 1,
            Received::Input(InputEvent::KeyUp(_)) => down -= 1,
            Received::Input(_) | Received::Action(..) => {}
        }
    }
    assert!(down <= 0, "a key stayed down: {:?}", fake.received());
}

#[test]
fn the_key_is_ctrl_and_pressed_only_once_the_setting_turns_it_on() {
    assert_eq!(FRONT_TAP, InputKey::Modifier(Modifier::Ctrl));
    assert!(!Drive::default().front_tap);
}

#[test]
fn a_desktop_that_gives_the_front_is_asked_once_and_no_key_is_pressed() {
    for run in [drive, tap] {
        let mut fake = behind(FrontRule::Gives);
        let result = run(&mut fake, "window front");
        assert_eq!((result.done, result.stopped), (1, None));
        assert_eq!(fake.window_changes(), [FRONT]);
        assert!(fake.received().is_empty(), "{:?}", fake.received());
        assert!(in_front(&mut fake));
    }
}

/// With the setting off, a refusal is answered after one request, with
/// no key pressed, and the answer says that a click brings the window
/// forward.
#[test]
fn with_the_setting_off_a_refusal_asks_once_and_presses_nothing() {
    for rule in [FrontRule::AfterInput, FrontRule::Never] {
        let mut fake = behind(rule);
        let result = drive(&mut fake, "window front\nclick #2");
        let stop = result.stopped.expect("the line stops");
        assert_eq!((result.done, stop.line, result.dropped), (0, 1, 1));
        assert_eq!(stop.error.code, ErrorCode::Refused);
        assert_eq!(
            stop.error.message,
            "`window front` was asked for and the window does not read so: it is neither \
             minimized nor maximized, at -400,0, 1200 by 600, and not in front. The system \
             gives the front to a program in the background only at times, and did not now. \
             The person at the machine can bring the window forward with a click on it; then \
             send the lines that need it there"
        );
        assert_eq!(fake.window_changes(), [FRONT], "{rule:?}");
        assert!(fake.received().is_empty(), "{rule:?}");
        assert!(!in_front(&mut fake));
    }
}

#[test]
fn a_window_already_in_front_is_asked_nothing() {
    let mut fake = desk(true);
    fake.set_front_rule(FrontRule::Never);
    let result = drive(&mut fake, "window front");
    assert_eq!((result.done, result.stopped), (1, None));
    assert!(fake.window_changes().is_empty());
    assert!(fake.received().is_empty());
}

#[test]
fn a_refusal_is_answered_with_one_key_pressed_and_let_go_and_a_second_ask() {
    let mut fake = behind(FrontRule::AfterInput);
    let result = tap(&mut fake, "window front");
    assert_eq!((result.done, result.stopped), (1, None));
    // One press and its release, nothing between them, and no pointer.
    assert_eq!(fake.received(), [DOWN, UP]);
    assert_eq!(fake.window_changes(), [FRONT, FRONT]);
    assert!(in_front(&mut fake));
}

#[test]
fn a_window_that_stays_behind_is_refused_and_never_called_in_front() {
    let mut fake = behind(FrontRule::Never);
    let result = tap(&mut fake, "window front\nclick #2");
    let stop = result.stopped.expect("the line stops");
    assert_eq!((result.done, stop.line, result.dropped), (0, 1, 1));
    assert_eq!(stop.error.code, ErrorCode::Refused);
    assert_eq!(
        stop.error.message,
        "`window front` was asked for and the window does not read so: it is neither minimized \
         nor maximized, at -400,0, 1200 by 600, and not in front. The system gives the front to \
         a program in the background only at times, and did not now, also after a key press of \
         offhand's own. The person at the machine can bring the window forward with a click on \
         it; then send the lines that need it there"
    );
    // The key was let go, the desktop was asked twice and no more.
    assert_eq!(fake.received(), [DOWN, UP]);
    assert_eq!(fake.window_changes(), [FRONT, FRONT]);
    assert!(!in_front(&mut fake));
}

#[test]
fn a_minimized_window_is_not_brought_to_the_front() {
    let mut fake = behind(FrontRule::Gives);
    let result = drive(&mut fake, "window minimize\nwindow front");
    let stop = result.stopped.expect("the second line stops");
    assert_eq!((result.done, stop.line), (1, 2));
    assert_eq!(stop.error.code, ErrorCode::Refused);
    assert_eq!(
        stop.error.message,
        "the session's window is minimized, and a window is brought to the front only while it \
         is not; run `window restore` first. Nothing was changed"
    );
    assert_eq!(fake.window_changes(), [(WINDOW, WindowChange::Minimize)]);
    assert!(fake.received().is_empty());

    // Restored, it comes to the front, and the lines after it post.
    let mut fake = behind(FrontRule::AfterInput);
    let lines = "window minimize\nwindow restore\nwindow front\nclick #2";
    let result = tap(&mut fake, lines);
    assert_eq!((result.done, result.stopped), (4, None));
    let left = |down| match down {
        true => Received::Input(InputEvent::ButtonDown(Button::Left)),
        false => Received::Input(InputEvent::ButtonUp(Button::Left)),
    };
    let to = Received::Input(InputEvent::PointerMove { x: 140, y: 210 });
    assert_eq!(fake.received(), [DOWN, UP, to, left(true), left(false)]);
}

/// Whichever call to the platform fails, the key is not left down, and a
/// line that failed did not run.
#[test]
fn whatever_fails_the_key_is_let_go() {
    let mut pressed = 0;
    for calls in 0..40 {
        let mut fake = behind(FrontRule::AfterInput);
        let (mut session, number) = observed_tapping(&mut fake);
        fake.fail_after(calls, Error::new(ErrorCode::Io, "the desktop fails"));
        let result = session.run(&mut fake, number, &batch("window front"));
        let result = result.expect("the batch is taken");
        nothing_stays_down(&fake);
        pressed += usize::from(fake.received().contains(&DOWN));
        if let Some(stop) = &result.stopped {
            // As it is, or as the watch of the stop key or of the person
            // words a failure of its own.
            let said = &stop.error.message;
            assert!(said.contains("the desktop fails"), "{calls}: {said}");
            assert_eq!(result.done, 0);
        }
    }
    assert!(pressed > 2, "the failures never met a key that was down");
}

/// The person's own input ends the line where it is: before the key, or
/// between its press and its release, which the guard then makes.
#[test]
fn the_persons_own_input_pauses_the_line_and_the_key_is_let_go() {
    let (mut paused, mut ran) = (0, 0);
    for looks in 0..8 {
        let mut fake = behind(FrontRule::AfterInput);
        let drive = Drive {
            front_tap: true,
            ..grace(0)
        };
        let session = super::fixtures::session(Mode::Drive).with_person(&drive);
        let mut session: Session = session.with_pause(fake.sleeper());
        let number = session.observe(&mut fake).unwrap().0;
        fake.person().acts_after(looks, Duration::ZERO);
        let result = session.run(&mut fake, number, &batch("window front"));
        let result = result.expect("the batch is taken");
        nothing_stays_down(&fake);
        match &result.stopped {
            Some(stop) => {
                assert_eq!(stop.error.message, PAUSED, "after {looks} looks");
                assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
                assert!(session.paused());
                paused += 1;
            }
            None => ran += 1,
        }
    }
    assert!(paused > 2 && ran > 0, "{paused} paused and {ran} ran");
}

#[test]
fn a_refusal_after_the_key_is_named_in_auto_mode_as_begun() {
    for (drive, ways) in [
        (tapping(), vec![(1, Way::Begun)]),
        (Drive::default(), vec![]),
    ] {
        let mut fake = behind(FrontRule::Never);
        let (session, number) = observed(Mode::Auto, Desktop::Person, &mut fake);
        let mut session = session.with_person(&drive);
        let result = session.run(&mut fake, number, &batch("window front"));
        let result = result.expect("the batch is taken");
        assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
        assert_eq!(result.ways, ways);
    }
}

#[test]
fn only_drive_mode_presses_the_key() {
    for desktop in [Desktop::Person, Desktop::Own] {
        let mut fake = behind(FrontRule::AfterInput);
        let (session, number) = observed(Mode::Background, desktop, &mut fake);
        let mut session = session.with_person(&tapping());
        let result = session.run(&mut fake, number, &batch("window front"));
        assert!(result.unwrap().stopped.is_some(), "{desktop:?}");
        assert!(fake.received().is_empty(), "{desktop:?}");
        assert!(fake.window_changes().is_empty(), "{desktop:?}");
        assert!(!in_front(&mut fake), "{desktop:?}");
    }
}
