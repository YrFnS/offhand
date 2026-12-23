//! A session with several windows: it works on one at a time, nothing it
//! knows of one is taken for another's, and what counts for the session
//! goes on.

use std::time::Duration;

use super::auto_person_tests::REAL;
use super::auto_tests::allow;
use super::fixtures::{batch, fake, handle, session_with, stop_code, tree, window};
use super::opening_tests::only;
use super::pause_tests::observed;
use super::point_fixtures::picture;
use super::stop_key_tests::moments;
use super::{RealInput, Session};
use crate::config::{Allow, Limits};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::{Capabilities, Role};
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, ElementAction, RawElement, Window, WindowHandle};

pub(super) const TABLE: WindowHandle = WindowHandle(8);
pub(super) const PRESS: ElementAction = ElementAction::Press;

/// A second window, behind the fixture's.
pub(super) fn table() -> Window {
    Window {
        handle: TABLE,
        app: "Some App".to_owned(),
        title: "Apples".to_owned(),
        focused: false,
        ..window()
    }
}

/// What the second window holds. Its #2 is not the #2 of the first:
///
/// ```text
/// #1 window "Apples"
/// #2 button "Send"        press
/// #3 button "Save draft"  press
/// #4 field  "Row 12"      focus, set value, focused, holds "pears"
/// ```
pub(super) fn rows() -> RawElement {
    let node = |id, role, name| {
        let mut node = RawElement::new(handle(id), role, name);
        node.bounds = window().bounds.into();
        node
    };
    let buttons = [(12, "Send"), (13, "Save draft")].map(|(id, name)| {
        let mut button = node(id, Role::Button, name);
        button.capabilities.press = true;
        button
    });
    let mut row = node(14, Role::TextField, "Row 12");
    row.capabilities = Capabilities {
        focus: true,
        set_value: true,
        ..Capabilities::default()
    };
    row.state.focused = true;
    row.value = Some("pears".to_owned());
    let mut root = node(11, Role::Window, "Apples");
    root.children.extend(buttons);
    root.children.push(row);
    root
}

/// Both windows, the fixture's in front.
pub(super) fn desk() -> FakePlatform {
    let mut fake = fake();
    fake.set_window(table(), rows());
    fake
}

/// A session of `mode` that may have `most` windows and has the fixture's.
pub(super) fn several(mode: Mode, most: usize) -> Session {
    let limits = Limits {
        session_windows: most,
        ..Limits::default()
    };
    let mut session = session_with(mode, limits);
    session.window = None;
    let mut session = session.with_pause(|_| {}).with_windows();
    session.bind_to(&window()).unwrap();
    session
}

/// Turns to `to` and reads it.
pub(super) fn turn(session: &mut Session, fake: &mut FakePlatform, to: &Window) -> u64 {
    session.turn_to(to, false).unwrap();
    session.observe(fake).unwrap().0
}

pub(super) fn stale(
    session: &mut Session,
    fake: &mut FakePlatform,
    number: u64,
    lines: &str,
) -> String {
    let error = session.run(fake, number, &batch(lines)).unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef, "{error}");
    error.message
}

pub(super) fn has(session: &Session) -> Vec<u64> {
    let windows = session.windows();
    windows.iter().map(|window| window.handle.0).collect()
}

#[test]
fn a_line_runs_on_the_current_window_and_only_for_its_latest_number() {
    let mut fake = desk();
    let mut session = several(Mode::Background, 8);
    let first = session.observe(&mut fake).unwrap().0;
    session.turn_to(&table(), false).unwrap();
    // Between the turn and the read no line of either number runs.
    let unread = stale(&mut session, &mut fake, first, "click #2");
    assert!(unread.contains("observe"), "{unread}");
    let second = session.observe(&mut fake).unwrap().0;
    assert_eq!(
        stale(&mut session, &mut fake, first, "click \"Save draft\""),
        "snapshot 1 is not the current one (2), which is of the window 8 \"Some App\" \
         \"Apples\"; observe the window that is meant"
    );
    let ran = session.run(&mut fake, second, &batch("click #3\nclick \"Save draft\""));
    assert_eq!(ran.unwrap().done, 2);
    let pressed = [13, 13].map(|id| Received::Action(handle(id), PRESS));
    assert_eq!(fake.received(), pressed);
    // Back again: the number of neither earlier read is good.
    let third = turn(&mut session, &mut fake, &window());
    for old in [first, second] {
        let said = stale(&mut session, &mut fake, old, "click #2");
        assert!(
            said.contains("(3), which is of the window 7 \"Mail\""),
            "{said}"
        );
    }
    session.run(&mut fake, third, &batch("click #2")).unwrap();
    assert_eq!(fake.received()[2], Received::Action(handle(2), PRESS));
    assert_eq!(has(&session), [7, 8]);
}

#[test]
fn the_gate_judges_a_line_on_the_window_it_acts_on() {
    let mut fake = desk();
    let mut session = several(Mode::Background, 8);
    let first = session.observe(&mut fake).unwrap().0;
    // "Save draft" there, and "Send" here.
    let ran = session.run(&mut fake, first, &batch("click #2")).unwrap();
    assert_eq!(ran.stopped, None);
    let second = turn(&mut session, &mut fake, &table());
    let ran = session.run(&mut fake, second, &batch("click #2")).unwrap();
    assert_eq!(stop_code(&ran), Some(ErrorCode::NeedsConfirm));
    assert_eq!(fake.received().len(), 1);
}

#[test]
fn the_picture_and_the_text_of_one_window_are_not_the_others() {
    let mut fake = desk();
    let mut session = several(Mode::Background, 8);
    session.observe(&mut fake).unwrap();
    session.pictured(picture(1200, 600));
    session.text(&mut fake, 4, 0).unwrap();
    // A point of that picture, once the session turned to the other.
    session.turn_to(&table(), false).unwrap();
    assert!(session.picture.is_none() && session.snapshot.is_none());
    let unread = session.text(&mut fake, 4, 0).unwrap_err();
    assert_eq!(unread.code, ErrorCode::StaleRef);
    let second = session.observe(&mut fake).unwrap().0;
    let said = stale(&mut session, &mut fake, second, "click 640,400");
    assert!(said.contains("the session sent none with its current snapshot"));
    // The #4 here is another text, and not a change of the one there.
    let piece = session.text(&mut fake, 4, 1).unwrap();
    assert!(!piece.changed);
}

#[test]
fn the_field_that_focus_named_is_forgotten_with_its_window() {
    let mut fake = desk();
    fake.set_shown(true);
    let mut session = several(Mode::Background, 8)
        .on_desktop(Desktop::Own)
        .unwrap();
    let first = session.observe(&mut fake).unwrap().0;
    let ran = session.run(&mut fake, first, &batch("focus #4\ntype \"x\""));
    assert_eq!(ran.unwrap().stopped, None);
    assert_eq!(fake.posted().len(), 1);
    session.turn_to(&table(), false).unwrap();
    assert_eq!((session.typing, session.stirred), (None, false));
    let second = session.observe(&mut fake).unwrap().0;
    let ran = session
        .run(&mut fake, second, &batch("type \"x\""))
        .unwrap();
    assert!(ran.stopped.is_some() && fake.posted().len() == 1);
}

#[test]
fn what_an_open_line_brought_is_not_looked_in_from_another_window() {
    let mut fake = desk();
    fake.set_installed(&["Notes"]);
    let notes = Window {
        handle: WindowHandle(9),
        app: "Notes".to_owned(),
        ..table()
    };
    fake.brings("Notes", Duration::from_millis(900), notes, tree());
    let mut session = several(Mode::Background, 8);
    session = session.with_pause(fake.sleeper()).with_clock(fake.clock());
    session = session.on_desktop(Desktop::Own).unwrap();
    let first = session.observe(&mut fake).unwrap().0;
    let open = batch("open \"Notes\"");
    session
        .run_opening(&mut fake, first, &open, &mut only)
        .unwrap();
    assert!(session.opened_unseen());
    session.turn_to(&table(), false).unwrap();
    assert!(!session.opened_unseen() && session.opening.opened.is_none());
    let second = session.observe(&mut fake).unwrap().0;
    // The window it looks in closes, and one of the opened app comes: that
    // is not where the caller meant the line.
    fake.close_window_after(Duration::from_millis(100), TABLE);
    let lines = batch("wait \"Nowhere\"\nclick \"Save draft\"");
    let ran = session.run_opening(&mut fake, second, &lines, &mut only);
    assert_eq!(stop_code(&ran.unwrap()), Some(ErrorCode::StaleRef));
    assert_eq!(session.window, Some(TABLE));
    assert!(fake.received().is_empty());
}

#[test]
fn the_stop_the_pause_and_the_count_of_lines_are_the_sessions() {
    // The count.
    let mut fake = desk();
    let mut session = several(Mode::Background, 8);
    session.limits.session_lines = 3;
    let first = session.observe(&mut fake).unwrap().0;
    session
        .run(&mut fake, first, &batch("wait 1\nwait 1"))
        .unwrap();
    let second = turn(&mut session, &mut fake, &table());
    let ran = session.run(&mut fake, second, &batch("wait 1\nwait 1"));
    let ran = ran.unwrap();
    assert_eq!((ran.done, stop_code(&ran)), (1, Some(ErrorCode::Refused)));

    // The pause.
    let mut fake = desk();
    let mut session = several(Mode::Drive, 8);
    let first = session.observe(&mut fake).unwrap().0;
    fake.person().acts_after(0, Duration::from_secs(9));
    let ran = session.run(&mut fake, first, &batch("key tab")).unwrap();
    assert_eq!(stop_code(&ran), Some(ErrorCode::Refused));
    let second = turn(&mut session, &mut fake, &table());
    assert!(session.paused());
    let error = session
        .run(&mut fake, second, &batch("wait 1"))
        .unwrap_err();
    assert!(error.message.contains("The session is paused"), "{error}");

    // The stop.
    let mut fake = desk();
    let mut session = several(Mode::Background, 8);
    session.observe(&mut fake).unwrap();
    fake.press(&moments([0, 100]));
    session.may_act(&mut fake).unwrap_err();
    session.turn_to(&table(), false).unwrap();
    let error = session.observe(&mut fake).unwrap_err();
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(session.stopped());
}

#[test]
fn the_person_is_asked_for_real_input_once_whatever_the_window() {
    for (answer, says) in [(Answer::Yes, "allowed"), (Answer::No, "refused")] {
        let mut fake = desk();
        let (session, _) = observed(Mode::Auto, &mut fake, &allow(Allow::Ask));
        let mut session = session.with_windows();
        session.names(window());
        let first = session.observe(&mut fake).unwrap().0;
        fake.answer(answer);
        session.run(&mut fake, first, &batch(REAL)).unwrap();
        assert_eq!(fake.asked().len(), 1);
        let posted = fake.received().len();
        let second = turn(&mut session, &mut fake, &table());
        // Real input goes to the window in front, and this one is behind.
        let ran = session.run(&mut fake, second, &batch("key tab")).unwrap();
        assert!(ran.stopped.is_some(), "{says}");
        assert_eq!(fake.received().len(), posted, "{says}: nothing was posted");
        assert_eq!(fake.asked().len(), 1, "{says}: asked once");
        assert_eq!(session.real_input().map(RealInput::word), Some(says));
    }
}
