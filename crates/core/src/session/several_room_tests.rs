//! Which windows a session has: as many as `limits.session_windows` allows,
//! those its lines opened among them, and none that closed.

use std::time::Duration;

use super::Session;
use super::fixtures::{WINDOW, batch, handle, show, stop_code, tree, window};
use super::opening_tests::{only, unbound};
use super::owned_tests::{dialog, dialog_window};
use super::several_tests::{PRESS, TABLE, desk, has, rows, several, stale, table, turn};
use crate::agents::fixtures::Folder;
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Window, WindowHandle};

#[test]
fn a_window_too_many_is_refused_by_the_name_of_the_setting() {
    let mut fake = desk();
    let mut session = several(Mode::Background, 1);
    let first = session.observe(&mut fake).unwrap().0;
    let refused = session.turn_to(&table(), false).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Refused);
    assert_eq!(
        refused.message,
        "this session is bound to the window 7 \"Mail\" \"Inbox\"; limits.session_windows is 1, so \
         another window needs another offhand mcp server"
    );
    // Nothing changed: the number is still good.
    session.run(&mut fake, first, &batch("click #2")).unwrap();
    // Its own is none too many, and with room there is another.
    session.turn_to(&window(), false).unwrap();
    let mut session = several(Mode::Background, 2);
    session.turn_to(&table(), false).unwrap();
    session.turn_to(&window(), false).unwrap();
    let third = Window {
        handle: WindowHandle(9),
        ..table()
    };
    let refused = session.turn_to(&third, false).unwrap_err().message;
    let said = "limits.session_windows allows (2): 7, 8; no other is added until one of them";
    assert!(refused.contains(said), "{refused}");
    // One it leaves makes room.
    session.turn_to(&third, true).unwrap();
    assert_eq!(has(&session), [9, 8]);
}

#[test]
fn a_window_that_closed_is_let_go_of_and_no_other_takes_its_place() {
    let folder = Folder::new("session-several-closed");
    let mut fake = desk();
    let mut session = several(Mode::Background, 2).with_seat(Some(folder.agent("a")));
    let first = session.observe(&mut fake).unwrap().0;
    session.run(&mut fake, first, &batch("click #2")).unwrap();
    let second = turn(&mut session, &mut fake, &table());
    assert_eq!(session.let_go_of_closed(&mut fake), []);
    // The other one of its windows.
    fake.close(WINDOW);
    assert_eq!(session.let_go_of_closed(&mut fake), [WINDOW]);
    assert_eq!(has(&session), [8]);
    let other = folder.agent("b");
    let mut none = |_| Ok(Vec::new());
    other.claim(None, WINDOW, &mut none).unwrap();
    session.run(&mut fake, second, &batch("click #3")).unwrap();
    // The current one: it has none then, and no line looks for another.
    show(&mut fake, tree());
    fake.close(TABLE);
    assert_eq!(session.let_go_of_closed(&mut fake), [TABLE]);
    assert_eq!((has(&session), session.window), (vec![], None));
    let ran = session.run(&mut fake, second, &batch("click \"Save draft\""));
    let ran = ran.map(|ran| stop_code(&ran));
    let code = ran.unwrap_or_else(|error| Some(error.code));
    assert_eq!(code, Some(ErrorCode::StaleRef));
}

#[test]
fn one_that_may_have_a_single_window_keeps_it_though_it_closed() {
    let mut fake = desk();
    let mut session = several(Mode::Background, 1);
    session.observe(&mut fake).unwrap();
    fake.close(WINDOW);
    assert_eq!(session.let_go_of_closed(&mut fake), [WINDOW]);
    assert_eq!(session.window, Some(WINDOW));
}

#[test]
fn a_turn_that_fails_leaves_the_window_and_no_number_that_was_told() {
    let mut fake = desk();
    let mut session = several(Mode::Background, 8);
    let first = session.observe(&mut fake).unwrap().0;
    let before = session.turn_to(&table(), false).unwrap();
    // It was read, and what came after that failed.
    let second = session.observe(&mut fake).unwrap().0;
    session.turn_back(before);
    assert_eq!((has(&session), session.window), (vec![7], Some(WINDOW)));
    for number in [first, second] {
        stale(&mut session, &mut fake, number, "click \"Save draft\"");
    }
    let next = session.observe(&mut fake).unwrap().0;
    assert!(next > second);
    session.run(&mut fake, next, &batch("click #2")).unwrap();
    assert_eq!(fake.received(), [Received::Action(handle(2), PRESS)]);
}

#[test]
fn a_window_of_another_agent_is_not_taken_over_by_turning_to_it() {
    let folder = Folder::new("session-several");
    let (mut one, mut two) = (desk(), desk());
    let mut session = several(Mode::Background, 8).with_seat(Some(folder.agent("a")));
    let first = session.observe(&mut one).unwrap().0;
    session.run(&mut one, first, &batch("click #2")).unwrap();
    let mut other = several(Mode::Background, 8).with_seat(Some(folder.agent("b")));
    let theirs = turn(&mut other, &mut two, &table());
    other.run(&mut two, theirs, &batch("click #3")).unwrap();
    // It may read it, and no line acts on it.
    let second = turn(&mut session, &mut one, &table());
    let refused = session
        .run(&mut one, second, &batch("click #3"))
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::Refused);
    assert!(refused.message.contains("agent 2 (b)"), "{refused}");
    assert!(session.kept_off() && one.received().len() == 1);
    // Its own stayed its own meanwhile, and nothing is held against that.
    let ours = turn(&mut other, &mut two, &window());
    other.run(&mut two, ours, &batch("click #2")).unwrap_err();
    let third = turn(&mut session, &mut one, &window());
    assert!(!session.kept_off());
    session.run(&mut one, third, &batch("click #2")).unwrap();
}

#[test]
fn a_dialog_that_one_window_owns_is_worked_from_that_window_alone() {
    let mut fake = desk();
    let confirm = Window {
        handle: WindowHandle(9),
        ..dialog_window()
    };
    fake.set_owned(WINDOW, confirm, dialog());
    fake.set_shown(true);
    let session = several(Mode::Background, 8).on_desktop(Desktop::Own);
    let mut session = session.unwrap();
    // #4 is "Cancel" in the dialog, and a field of the other window.
    let first = session.observe(&mut fake).unwrap().0;
    let second = turn(&mut session, &mut fake, &table());
    stale(&mut session, &mut fake, first, "click #4");
    let ran = session.run(&mut fake, second, &batch("click \"Cancel\""));
    assert_eq!(stop_code(&ran.unwrap()), Some(ErrorCode::StaleRef));
    assert!(fake.received().is_empty());
    // Back at its window it is read and judged as it was.
    let third = turn(&mut session, &mut fake, &window());
    let ran = session.run(&mut fake, third, &batch("click #4\nclick #3"));
    let ran = ran.unwrap();
    assert_eq!((ran.done, fake.received().len()), (1, 1));
    assert_eq!(stop_code(&ran), Some(ErrorCode::NeedsConfirm), "\"Delete\"");
}

/// A desktop of the agent's own on which `open` brings the fixture window
/// and the second one, and a session with room for `most` windows.
fn opens(most: usize) -> (FakePlatform, Session) {
    let mut fake = FakePlatform::new();
    fake.set_installed(&["Mail", "Some App"]);
    fake.brings("Mail", Duration::ZERO, window(), tree());
    fake.brings("Some App", Duration::ZERO, table(), rows());
    let mut session = unbound(&fake);
    session.limits.session_windows = most;
    (fake, session.with_windows())
}

const BOTH: &str = "open \"Mail\"\nclick \"Save draft\"\nopen \"Some App\"\nclick \"Save draft\"";

#[test]
fn an_app_it_opens_is_one_more_window() {
    let (mut fake, mut session) = opens(8);
    let ran = session.run_opening(&mut fake, 0, &batch(BOTH), &mut only);
    assert_eq!(ran.unwrap().done, 4);
    let pressed = [2, 13].map(|id| Received::Action(handle(id), PRESS));
    assert_eq!(fake.received(), pressed);
    assert_eq!(
        has(&session),
        [8, 7],
        "the one opened last is the current one"
    );
    // And back to the first.
    let first = turn(&mut session, &mut fake, &window());
    session.run(&mut fake, first, &batch("click #2")).unwrap();
    assert_eq!(fake.received()[2], pressed[0]);
    assert_eq!(has(&session), [7, 8]);
}

#[test]
fn an_app_it_opens_has_no_window_past_the_setting() {
    let (mut fake, mut session) = opens(2);
    session.names(Window {
        handle: WindowHandle(9),
        ..table()
    });
    fake.set_window(
        Window {
            handle: WindowHandle(9),
            ..table()
        },
        rows(),
    );
    let ran = session.run_opening(&mut fake, 0, &batch(BOTH), &mut only);
    let ran = ran.unwrap();
    assert_eq!((ran.done, stop_code(&ran)), (3, Some(ErrorCode::Refused)));
    let said = &ran.stopped.unwrap().error.message;
    assert!(said.contains("limits.session_windows"), "{said}");
    assert_eq!((session.window, fake.received().len()), (Some(WINDOW), 1));
    // With a single one it stands in the place of the first, as ever.
    let (mut fake, mut session) = opens(1);
    let ran = session.run_opening(&mut fake, 0, &batch(BOTH), &mut only);
    assert_eq!(ran.unwrap().done, 4);
    assert_eq!(has(&session), [8]);
}
