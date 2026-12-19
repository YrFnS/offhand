//! `window maximize` on the person's desktop: drive mode maximizes the
//! session's window only while it is in front, since a system may bring a
//! window it maximizes forward (see `window`). On the agent's own desktop
//! nothing is in front and the line runs.

use super::fixtures::{WINDOW, batch};
use super::window_tests::{desk, observed};
use super::{BatchResult, Session};
use crate::actions::WindowChange;
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::Platform;
use crate::platform::fake::FakePlatform;

const MAXIMIZE: (crate::platform::WindowHandle, WindowChange) = (WINDOW, WindowChange::Maximize);

const BEHIND: &str = "the session's window is not in front, and on the person's desktop a \
                      window is maximized only while it is in front: the system may bring a \
                      window it maximizes forward, where it takes the keyboard, and only \
                      `window front` does that; run `window front` first. Nothing was changed";

fn drive(fake: &mut FakePlatform, lines: &str) -> (Session, BatchResult) {
    let (mut session, number) = observed(Mode::Drive, Desktop::Person, fake);
    let result = session.run(fake, number, &batch(lines)).unwrap();
    (session, result)
}

#[test]
fn a_window_behind_is_not_maximized_and_the_answer_names_window_front() {
    let mut fake = desk(false);
    let (_, result) = drive(&mut fake, "window maximize\nclick #2");
    let stop = result.stopped.expect("the line stops");
    assert_eq!((result.done, stop.line, result.dropped), (0, 1, 1));
    assert_eq!(stop.error.code, ErrorCode::Refused);
    assert_eq!(stop.error.message, BEHIND);
    // Nothing was asked of the desktop, and nothing was posted.
    assert!(fake.window_changes().is_empty());
    assert!(fake.received().is_empty());
    assert!(!fake.windows().unwrap()[0].focused);
}

#[test]
fn a_minimized_window_names_window_restore_before_window_front() {
    let mut fake = desk(true);
    let (_, result) = drive(&mut fake, "window minimize\nwindow maximize");
    let stop = result.stopped.expect("the second line stops");
    assert_eq!((result.done, stop.line), (1, 2));
    assert_eq!(stop.error.code, ErrorCode::Refused);
    assert_eq!(
        stop.error.message,
        "the session's window is minimized, and on the person's desktop a window is maximized \
         only while it is in front: the system may bring a window it maximizes forward, where \
         it takes the keyboard, and only `window front` does that; run `window restore` and \
         then `window front` first. Nothing was changed"
    );
    assert_eq!(fake.window_changes(), [(WINDOW, WindowChange::Minimize)]);
}

#[test]
fn a_window_in_front_is_maximized() {
    let mut fake = desk(true);
    let (_, result) = drive(&mut fake, "window maximize");
    assert_eq!((result.done, result.stopped), (1, None));
    assert_eq!(fake.window_changes(), [MAXIMIZE]);
}

#[test]
fn once_window_front_has_run_the_window_is_maximized() {
    let mut fake = desk(false);
    let (_, result) = drive(&mut fake, "window front\nwindow maximize");
    assert_eq!((result.done, result.stopped), (2, None));
    assert_eq!(
        fake.window_changes(),
        [(WINDOW, WindowChange::Front), MAXIMIZE]
    );
}

/// A maximized window behind is maximized already: the line asks the
/// desktop, which changes nothing, reads back what it is, and nothing
/// takes the front.
#[test]
fn a_maximized_window_behind_is_let_be() {
    // Maximized while behind, as a session on the agent's own desktop may
    // leave it: the fake keeps it behind.
    let mut fake = desk(false);
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let own = session.run(&mut fake, number, &batch("window maximize"));
    assert_eq!(own.unwrap().stopped, None);
    let (_, result) = drive(&mut fake, "window maximize");
    assert_eq!((result.done, result.stopped), (1, None));
    assert_eq!(fake.window_changes(), [MAXIMIZE, MAXIMIZE]);
    assert!(!fake.windows().unwrap()[0].focused);
    assert!(fake.received().is_empty());
}

#[test]
fn on_the_agents_own_desktop_a_window_behind_is_maximized() {
    let mut fake = desk(false);
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let result = session.run(&mut fake, number, &batch("window maximize"));
    assert_eq!(result.unwrap().stopped, None);
    assert_eq!(fake.window_changes(), [MAXIMIZE]);
}
