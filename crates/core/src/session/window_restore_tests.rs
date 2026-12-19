//! `window restore` of a minimized window on a desktop that may give a
//! window it brings back the front, as an X11 window manager does
//! (`Platform::restore_takes_front`): in drive mode on the person's desktop
//! the line is refused with nothing asked and names `window front`, which
//! brings the window back there (see `window`). A desktop that says its
//! restore activates nothing, as Windows, restores as before, and one
//! that says nothing is taken for the first kind.

use super::BatchResult;
use super::fixtures::{WINDOW, batch};
use super::window_tests::{Unbuilt, desk, observed};
use crate::actions::WindowChange;
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{Platform, WindowState};

const MINIMIZE: (crate::platform::WindowHandle, WindowChange) = (WINDOW, WindowChange::Minimize);
const FRONT: (crate::platform::WindowHandle, WindowChange) = (WINDOW, WindowChange::Front);

/// The fixture window behind another one, on a desktop that gives a
/// minimized window it brings back the front.
fn fronting() -> FakePlatform {
    let mut fake = desk(false);
    fake.set_restore_takes_front(true);
    fake
}

fn drive(fake: &mut FakePlatform, lines: &str) -> BatchResult {
    let (mut session, number) = observed(Mode::Drive, Desktop::Person, fake);
    session.run(fake, number, &batch(lines)).unwrap()
}

fn state(fake: &mut FakePlatform) -> WindowState {
    fake.window(WINDOW, None).expect("the window is read").state
}

#[test]
fn a_minimized_window_is_not_restored_and_the_answer_names_window_front() {
    let mut fake = fronting();
    let result = drive(&mut fake, "window minimize\nwindow restore\nclick #2");
    let stop = result.stopped.expect("the second line stops");
    assert_eq!((result.done, stop.line, result.dropped), (1, 2, 1));
    assert_eq!(stop.error.code, ErrorCode::Refused);
    assert_eq!(
        stop.error.message,
        "the session's window is minimized, and on this desktop a minimized window that is \
         brought back may take the front and the keyboard, and only `window front` does that; \
         run `window front`, which brings a minimized window back here. Nothing was changed"
    );
    // Nothing was asked for the restore, and the window is as it was.
    assert_eq!(fake.window_changes(), [MINIMIZE]);
    assert_eq!(state(&mut fake), WindowState::Minimized);
    assert!(!fake.windows().unwrap()[0].focused);
    assert!(fake.received().is_empty());
}

#[test]
fn window_front_brings_a_minimized_window_back_in_front() {
    let mut fake = fronting();
    let result = drive(&mut fake, "window minimize\nwindow front");
    assert_eq!((result.done, result.stopped), (2, None));
    assert_eq!(fake.window_changes(), [MINIMIZE, FRONT]);
    assert_eq!(state(&mut fake), WindowState::Normal);
    assert!(fake.windows().unwrap()[0].focused);
}

#[test]
fn the_lines_that_need_the_window_back_name_window_front_too() {
    for (line, what) in [("move 10,10", "moved"), ("resize 300x200", "resized")] {
        let mut fake = fronting();
        let result = drive(&mut fake, &format!("window minimize\nwindow {line}"));
        let stop = result.stopped.expect("the second line stops");
        assert_eq!(
            stop.error.message,
            format!(
                "the session's window is minimized, and a window is {what} only while it is \
                 not; run `window front` first. Nothing was changed"
            )
        );
    }
    let mut fake = fronting();
    let result = drive(&mut fake, "window minimize\nwindow maximize");
    let stop = result.stopped.expect("the second line stops");
    assert_eq!(
        stop.error.message,
        "the session's window is minimized, and on the person's desktop a window is maximized \
         only while it is in front: the system may bring a window it maximizes forward, where \
         it takes the keyboard, and only `window front` does that; run `window front` first. \
         Nothing was changed"
    );
    assert_eq!(fake.window_changes(), [MINIMIZE]);
}

/// A restore that only undoes a maximize brings nothing back, and runs.
#[test]
fn a_maximized_window_behind_is_restored() {
    // Maximized while behind, as a session on the agent's own desktop may
    // leave it: the fake keeps it behind.
    let mut fake = fronting();
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let own = session.run(&mut fake, number, &batch("window maximize"));
    assert_eq!(own.unwrap().stopped, None);
    let result = drive(&mut fake, "window restore");
    assert_eq!((result.done, result.stopped), (1, None));
    assert_eq!(state(&mut fake), WindowState::Normal);
    assert!(!fake.windows().unwrap()[0].focused);
}

/// The rule is drive mode's on the person's desktop: on the agent's own
/// nothing is in front, and a minimized window is restored.
#[test]
fn on_the_agents_own_desktop_a_minimized_window_is_restored() {
    let mut fake = fronting();
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let lines = batch("window minimize\nwindow restore");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((result.done, result.stopped), (2, None));
    assert_eq!(state(&mut fake), WindowState::Normal);
    assert!(!fake.windows().unwrap()[0].focused);
}

/// A desktop that says its restore activates nothing restores a minimized
/// window, and `window front` of one names `window restore`
/// (`window_front_tests`).
#[test]
fn a_desktop_whose_restore_activates_nothing_restores_a_minimized_window() {
    let mut fake = desk(false);
    let result = drive(&mut fake, "window minimize\nwindow restore");
    assert_eq!((result.done, result.stopped), (2, None));
    assert_eq!(state(&mut fake), WindowState::Normal);
    assert!(!fake.windows().unwrap()[0].focused);
}

/// A platform that has not said (the trait's own body) is taken for one
/// whose restore may take the front, so a new platform brings no minimized
/// window back unchecked. The fake says that its restore does not, until
/// a test scripts otherwise.
#[test]
fn a_platform_that_has_not_said_is_taken_to_bring_a_window_back_in_front() {
    assert!(Unbuilt(desk(false)).restore_takes_front());
    assert!(!desk(false).restore_takes_front());
}
