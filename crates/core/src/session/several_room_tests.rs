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
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{MadeBy, Window, WindowHandle};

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
    other
        .claim(None, WINDOW, &mut none, &mut |_| MadeBy::Unknown)
        .unwrap();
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
    // Nor are those that lines sent ahead for the other window may give.
    for ahead in second..second + 3 {
        let lines = batch("click \"Save draft\"");
        let ran = session.run_opening(&mut fake, ahead, &lines, &mut only);
        assert_eq!(ran.unwrap_err().code, ErrorCode::StaleRef, "{ahead}");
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

/// The desktop of `desk`, where `open "Some App"` brings the second window,
/// and a session with room for `most` that read the first.
fn at_the_first(most: usize) -> (FakePlatform, Session, u64) {
    let mut fake = desk();
    fake.close(TABLE);
    fake.set_installed(&["Some App"]);
    let session = several(Mode::Background, most)
        .with_pause(fake.sleeper())
        .with_clock(fake.clock());
    let mut session = session.on_desktop(Desktop::Own).unwrap();
    let first = session.observe(&mut fake).unwrap().0;
    (fake, session, first)
}

#[test]
fn a_number_from_before_an_open_is_of_no_window_it_brought() {
    // The look that follows may have read the window before it failed.
    let looks = [None].into_iter().chain((0..12).map(Some));
    let (mut told_none, click) = (0, "click \"Save draft\"");
    for (most, look) in looks.flat_map(|look| [(1, look), (8, look)]) {
        let (mut fake, mut session, first) = at_the_first(most);
        fake.brings("Some App", Duration::ZERO, table(), rows());
        let opens = batch(&format!("open \"Some App\"\n{click}"));
        let ran = session.run_opening(&mut fake, first, &opens, &mut only);
        assert_eq!((ran.unwrap().done, session.window), (2, Some(TABLE)));
        if let Some(calls) = look {
            session.limits.settle_most_millis = session.limits.settle_quiet_millis;
            fake.fail_after(calls, Error::new(ErrorCode::Io, "no answer in time"));
            if session.settle(&mut fake).is_ok() {
                continue;
            }
        }
        told_none += 1;
        assert_eq!(session.number(), first, "the caller was told no other");
        // The first window has a button of that name too.
        let ran = session.run_opening(&mut fake, first, &batch(click), &mut only);
        let error = ran.unwrap_err();
        assert_eq!(error.code, ErrorCode::StaleRef);
        assert!(error.message.contains("window, 8 \"Some App\""), "{error}");
        assert_eq!(fake.received(), [Received::Action(handle(13), PRESS)]);
        // Once it is read it goes on.
        let next = session.observe(&mut fake).unwrap().0;
        let ran = session.run_opening(&mut fake, next, &batch(click), &mut only);
        assert_eq!(ran.unwrap().done, 1);
    }
    assert!(told_none > 2, "no look failed");
}

#[test]
fn a_window_that_closes_for_the_real_one_takes_no_room() {
    for most in [1, 2, 3] {
        let (mut fake, mut session, first) = at_the_first(most);
        fake.set_program("Some App", "Some App");
        let mut splash = rows();
        splash.children.clear();
        fake.brings("Some App", Duration::ZERO, table(), splash);
        fake.close_window_after(Duration::from_millis(900), TABLE);
        let real = Window {
            handle: WindowHandle(9),
            ..table()
        };
        fake.brings("Some App", Duration::from_millis(1000), real, rows());
        let opens = batch("open \"Some App\"\nclick \"Save draft\"");
        let ran = session.run_opening(&mut fake, first, &opens, &mut only);
        assert_eq!(ran.unwrap().stopped, None, "{most}");
        let kept: &[u64] = if most == 1 { &[9] } else { &[9, 7] };
        assert_eq!(has(&session), kept);
    }
}
