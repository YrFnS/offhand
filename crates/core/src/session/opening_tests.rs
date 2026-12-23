//! A batch that opens an app and works in its window.

use super::fixtures::{SCROLL, WINDOW, batch, handle, rules, tree, window};
use super::names_tests::millis;
use super::{BatchResult, Screen, Session, by_name};
use crate::config::{Actions, Limits};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{ElementAction, Platform, Window};

/// A machine whose app "Mail" shows its window `after` a time.
fn machine(after: u64) -> FakePlatform {
    let mut fake = FakePlatform::new();
    fake.set_installed(&["Mail"]);
    fake.brings("Mail", millis(after), window(), tree());
    fake
}

pub(super) fn unbound(fake: &FakePlatform) -> Session {
    let actions = Actions {
        scroll_amount: SCROLL,
    };
    let session = Session::unbound(Mode::Background, rules(), Limits::default(), actions);
    let session = session.on_desktop(Desktop::Own).unwrap();
    session.with_pause(fake.sleeper()).with_clock(fake.clock())
}

/// The only one of `windows`, as the server takes it.
pub(super) fn only(_: &dyn Platform, windows: Vec<Window>) -> Result<Window, Error> {
    match windows.as_slice() {
        [only] => Ok(only.clone()),
        [] => panic!("nobody is asked to choose from no window"),
        [_, _, ..] => Err(Error::new(ErrorCode::InvalidArgs, "which one?")),
    }
}

pub(super) fn run(
    session: &mut Session,
    fake: &mut FakePlatform,
    lines: &str,
) -> Result<BatchResult, Error> {
    session.run_opening(fake, 0, &batch(lines), &mut only)
}

#[test]
fn a_line_names_an_element_of_the_app_opened_before_it() {
    let mut fake = machine(600);
    let mut session = unbound(&fake);
    let lines = "open \"Mail\"\nwait \"unread\"\nclick \"Save draft\"\nset \"To\" \"sam\"";
    let ran = run(&mut session, &mut fake, lines).unwrap();
    assert_eq!((ran.done, ran.dropped, ran.stopped), (4, 0, None));
    assert!(ran.began && session.bound());
    let set = ElementAction::SetValue("sam".to_owned());
    let wanted = [
        Received::Action(handle(2), ElementAction::Press),
        Received::Action(handle(4), set),
    ];
    assert_eq!(fake.received(), wanted);
    // Each name comes after a line that acted: one rest of 150 ms before it.
    assert_eq!(fake.slept(), millis(600 + 2 * 150));
    // It is the session's window from then on.
    assert_eq!(session.observe(&mut fake).unwrap().0, 1);
}

#[test]
fn a_line_that_stops_is_counted_in_the_whole_batch() {
    let mut fake = machine(0);
    let mut session = unbound(&fake);
    let lines = "open \"Mail\"\nclick \"Send\"\nclick \"Save draft\"";
    let ran = run(&mut session, &mut fake, lines).unwrap();
    let stop = ran.stopped.unwrap();
    assert_eq!((ran.done, stop.line, ran.dropped), (1, 2, 1));
    // A name brings no approval with it.
    assert_eq!(stop.error.code, ErrorCode::NeedsConfirm);
    assert!(fake.received().is_empty());
}

#[test]
fn a_window_that_does_not_come_stops_the_line_that_needs_it() {
    let mut fake = machine(5000);
    let mut session = unbound(&fake);
    let lines = "open \"Mail\"\nclick \"Save draft\"\nclick \"Save draft\"";
    let ran = run(&mut session, &mut fake, lines).unwrap();
    let stop = ran.stopped.unwrap();
    assert_eq!((ran.done, stop.line, ran.dropped), (1, 2, 1));
    assert_eq!(
        stop.error.message,
        "no window that `open \"Mail\"` brought can be told from the others, so nothing after \
         that line was done; there is no window yet"
    );
    assert_eq!(fake.slept(), millis(1500));
    assert!(ran.began && !session.bound());
}

#[test]
fn an_app_that_does_not_open_drops_the_rest_unlooked() {
    let mut fake = machine(0);
    let mut session = unbound(&fake);
    let ran = run(
        &mut session,
        &mut fake,
        "open \"Post\"\nclick \"Save draft\"",
    )
    .unwrap();
    assert_eq!((ran.done, ran.dropped), (0, 1));
    assert!(!session.bound() && fake.received().is_empty());
}

#[test]
fn a_number_or_a_point_fails_whole_before_anything_is_opened() {
    for lines in [
        "open \"Mail\"\nclick #2",
        "open \"Mail\"\nclick \"Save draft\"\nclick #2",
        "open \"Mail\"\ndrag \"Save draft\" #2",
        "open \"Mail\"\nclick \"Save draft\"\nclick 10,10",
    ] {
        assert!(!by_name(&batch(lines)), "{lines}");
        let mut fake = machine(0);
        let mut session = unbound(&fake);
        let error = run(&mut session, &mut fake, lines).unwrap_err();
        assert_eq!(error.code, ErrorCode::StaleRef, "{lines}");
        assert!(fake.opened().is_empty(), "{lines}");
    }
}

#[test]
fn nothing_to_do_in_a_window_that_was_just_opened_is_still_news() {
    let mut fake = machine(0);
    let mut session = unbound(&fake);
    let mut boxed = tree();
    boxed.children[0].capabilities.toggle = true;
    boxed.children[0].state.checked = Some(true);
    fake.brings("Mail", millis(0), window(), boxed);
    let ran = run(
        &mut session,
        &mut fake,
        "open \"Mail\"\ncheck \"Save draft\"",
    )
    .unwrap();
    assert_eq!((ran.done, ran.screen), (2, Screen::NotLooked));
}

#[test]
fn a_session_that_has_its_window_keeps_it_while_its_lines_open_nothing() {
    let mut fake = super::fixtures::fake();
    let mut session = unbound(&fake);
    session.bind(WINDOW).unwrap();
    let mut other = |_: &dyn Platform, _: Vec<_>| panic!("the session has its window");
    let lines = batch(r#"click "Save draft""#);
    let ran = session.run_opening(&mut fake, 0, &lines, &mut other);
    assert_eq!(ran.unwrap().stopped, None);
}
