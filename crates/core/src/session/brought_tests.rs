//! Which window the lines after an `open` look in: the one it brought, and
//! never another. Every window here has a "Save draft", so a line that
//! looked in the wrong one would press it there.

use super::fixtures::{WINDOW, batch, fake as mail, handle, tree, window};
use super::names_tests::millis;
use super::opening_tests::{only, run, unbound};
use super::{BatchResult, Session};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, ElementAction, ElementHandle, RawElement, Window, WindowHandle};

/// What a machine is scripted to do once an `open` line runs.
type Scene = fn(&mut FakePlatform);

/// A window of `app` that is not in front.
fn window_of(app: &str, number: u64) -> Window {
    Window {
        handle: WindowHandle(number),
        app: app.to_owned(),
        focused: false,
        ..window()
    }
}

/// `tree()` as the window `number` holds it, with handles of its own.
fn tree_of(number: u64) -> RawElement {
    let mut root = tree();
    root.handle.0 += number * 1000;
    for child in &mut root.children {
        child.handle.0 += number * 1000;
    }
    root
}

/// "Save draft" pressed in the window `number`, or with 0 in the fixture's.
fn saved(number: u64) -> Received {
    let handle = ElementHandle(handle(2).0 + number * 1000);
    Received::Action(handle, ElementAction::Press)
}

/// A desktop where "Mail" runs and "Paint" can be opened, and a session
/// that has the window of Mail.
fn in_mail() -> (FakePlatform, Session) {
    let mut fake = mail();
    fake.set_installed(&["Mail", "Paint"]);
    let mut session = unbound(&fake);
    session.bind(WINDOW).unwrap();
    (fake, session)
}

/// Asserts that `ran` did `done` lines and that the next one stopped with
/// `code`, and gives its message.
fn refused(ran: BatchResult, done: usize, code: ErrorCode) -> String {
    let stop = ran.stopped.expect("the line stops");
    assert_eq!((ran.done, stop.line), (done, done + 1));
    assert_eq!(stop.error.code, code, "{}", stop.error.message);
    stop.error.message
}

const SAVE: &str = "click \"Save draft\"";

#[test]
fn a_line_looks_in_the_window_the_open_before_it_brought() {
    let (mut fake, mut session) = in_mail();
    fake.brings("Paint", millis(200), window_of("Paint", 9), tree_of(9));
    let lines = format!("{SAVE}\nopen \"Paint\"\nwait \"unread\"\n{SAVE}");
    let ran = run(&mut session, &mut fake, &lines).unwrap();
    assert_eq!((ran.done, ran.stopped), (4, None));
    assert_eq!(fake.received(), [saved(0), saved(9)]);
    // It is the session's from then on.
    run(&mut session, &mut fake, SAVE).unwrap();
    assert_eq!(fake.received().last(), Some(&saved(9)));
}

#[test]
fn the_last_open_before_a_line_decides_with_no_window_yet_too() {
    // Paint never comes, and Mail's is the only window there is.
    let lines = format!("open \"Mail\"\nopen \"Paint\"\n{SAVE}");
    let mut fake = FakePlatform::new();
    fake.set_installed(&["Mail", "Paint"]);
    fake.brings("Mail", millis(0), window(), tree());
    let mut session = unbound(&fake);
    let ran = run(&mut session, &mut fake, &lines).unwrap();
    let said = refused(ran, 2, ErrorCode::StaleRef);
    assert!(said.contains("`open \"Paint\"`"), "{said}");
    assert!(said.contains("the windows there: 7 \"Mail\" \"Inbox\""));
    assert!(fake.received().is_empty() && !session.bound());
    // A later batch still means Paint.
    let ran = run(&mut session, &mut fake, SAVE).unwrap();
    refused(ran, 0, ErrorCode::StaleRef);
    assert!(fake.received().is_empty());

    // The same when the batch before held the two `open` lines alone.
    let mut fake = FakePlatform::new();
    fake.set_installed(&["Mail", "Paint"]);
    fake.brings("Mail", millis(0), window(), tree());
    let mut session = unbound(&fake);
    let opens = "open \"Mail\"\nopen \"Paint\"";
    run(&mut session, &mut fake, opens).unwrap();
    let ran = run(&mut session, &mut fake, SAVE).unwrap();
    let said = refused(ran, 0, ErrorCode::StaleRef);
    assert!(said.contains("`open \"Paint\"`"), "{said}");
    assert!(fake.received().is_empty());

    // An `open` that comes after the line says nothing about it.
    let mut fake = FakePlatform::new();
    fake.set_installed(&["Mail", "Paint"]);
    fake.brings("Mail", millis(0), window(), tree());
    fake.brings("Paint", millis(0), window_of("Paint", 9), tree_of(9));
    let mut session = unbound(&fake);
    let lines = format!("open \"Mail\"\n{SAVE}\nopen \"Paint\"\n{SAVE}");
    let ran = run(&mut session, &mut fake, &lines).unwrap();
    assert_eq!((ran.done, ran.stopped), (4, None));
    assert_eq!(fake.received(), [saved(0), saved(9)]);
}

#[test]
fn a_name_after_a_batch_that_ended_with_an_open_is_not_looked_for_in_the_old_window() {
    for line in [SAVE, "wait \"unread\""] {
        let (mut fake, mut session) = in_mail();
        fake.brings("Paint", millis(0), window_of("Paint", 9), tree_of(9));
        run(&mut session, &mut fake, "open \"Paint\"").unwrap();
        assert!(session.opened_unseen());
        let refused = run(&mut session, &mut fake, line).unwrap_err();
        assert_eq!(refused.code, ErrorCode::StaleRef);
        assert!(refused.message.starts_with("an `open` line ran since"));
        assert!(fake.received().is_empty());
        // With its `open` in front of it, it says which window it means.
        let again = format!("open \"Paint\"\n{line}");
        fake.brings("Paint", millis(0), window_of("Paint", 10), tree_of(10));
        fake.close(WindowHandle(9));
        run(&mut session, &mut fake, &again).unwrap();
        assert!(!fake.received().contains(&saved(0)) && !session.opened_unseen());
    }
}

#[test]
fn a_window_that_cannot_be_told_stops_the_batch_and_the_session_keeps_its_own() {
    let nothing = |_: &mut FakePlatform| {};
    let two = |fake: &mut FakePlatform| {
        for number in [9, 10] {
            let place = window_of("Paint", number);
            fake.brings("Paint", millis(0), place, tree_of(number));
        }
    };
    let another = |fake: &mut FakePlatform| {
        fake.brings("Paint", millis(0), window_of("Post", 9), tree_of(9));
    };
    let old = |fake: &mut FakePlatform| fake.set_window(window_of("Paint", 9), tree_of(9));
    let cases: [(Scene, ErrorCode); 4] = [
        (nothing, ErrorCode::StaleRef),
        (two, ErrorCode::InvalidArgs),
        (another, ErrorCode::StaleRef),
        // One it had before, and nothing says that the start is done with.
        (old, ErrorCode::StaleRef),
    ];
    for (at, (has, code)) in cases.into_iter().enumerate() {
        let (mut fake, mut session) = in_mail();
        has(&mut fake);
        let ran = run(&mut session, &mut fake, &format!("open \"Paint\"\n{SAVE}"));
        refused(ran.unwrap(), 1, code);
        assert!(fake.received().is_empty(), "case {at}");
        assert_eq!(fake.slept(), millis(1500), "case {at}");
        // The next batch may still mean that window, until its caller was
        // shown the one the session has.
        let unseen = run(&mut session, &mut fake, SAVE).unwrap_err();
        assert_eq!(unseen.code, ErrorCode::StaleRef, "case {at}");
        assert!(fake.received().is_empty(), "case {at}");
        let number = session.observe(&mut fake).unwrap().0;
        let ran = session.run_opening(&mut fake, number, &batch(SAVE), &mut only);
        assert_eq!(ran.unwrap().stopped, None, "case {at}");
        assert_eq!(fake.received(), [saved(0)], "case {at}");
    }
}

#[test]
fn a_window_the_app_had_is_taken_once_it_is_known_to_be_brought_back() {
    let lines = format!("open \"Paint\"\n{SAVE}");
    // How long the name then waits for the window to rest.
    let rest = millis(150);
    // It took the front: that says it at once.
    let (mut fake, mut session) = in_mail();
    fake.set_window(window_of("Paint", 9), tree_of(9));
    let in_front = Window {
        focused: true,
        ..window_of("Paint", 9)
    };
    fake.brings("Paint", millis(100), in_front, tree_of(9));
    run(&mut session, &mut fake, &lines).unwrap();
    assert_eq!(fake.received(), [saved(9)]);
    assert_eq!(fake.slept(), millis(100) + rest);

    // The start handed over: a new window has its time to come first.
    let (mut fake, mut session) = in_mail();
    fake.set_window(window_of("Paint", 9), tree_of(9));
    fake.set_program("Paint", "Paint");
    fake.hands_over();
    run(&mut session, &mut fake, &lines).unwrap();
    assert_eq!(fake.received(), [saved(9)]);
    assert_eq!(fake.slept(), millis(1500) + rest);

    let (mut fake, mut session) = in_mail();
    fake.set_window(window_of("Paint", 9), tree_of(9));
    fake.set_program("Paint", "Paint");
    fake.hands_over();
    fake.brings("Paint", millis(700), window_of("Paint", 10), tree_of(10));
    run(&mut session, &mut fake, &lines).unwrap();
    assert_eq!(fake.received(), [saved(10)]);
}

#[test]
fn the_window_is_that_of_the_program_that_was_started() {
    let lines = format!("open \"Paint\"\n{SAVE}");
    for (program, taken) in [
        (Some("mspaint"), true),
        (Some("other"), false),
        (None, false),
    ] {
        let (mut fake, mut session) = in_mail();
        fake.brings("Paint", millis(0), window_of("MSPaint", 9), tree_of(9));
        if let Some(program) = program {
            fake.set_program("Paint", program);
        }
        let ran = run(&mut session, &mut fake, &lines).unwrap();
        assert_eq!(ran.stopped.is_none(), taken, "{program:?}");
        assert_eq!(fake.received() == [saved(9)], taken, "{program:?}");
    }
    // An address is shown by whatever was started for it.
    let shows = "open \"https://example.org/\"\nwait \"unread\"";
    for program in [Some("msedge"), None] {
        let (mut fake, mut session) = in_mail();
        let place = window_of("msedge", 9);
        fake.brings("https://example.org/", millis(0), place, tree_of(9));
        if let Some(program) = program {
            fake.set_program("https://example.org/", program);
        }
        // The person says yes to the address, which is no app's name.
        fake.answer(Answer::Yes);
        let ran = run(&mut session, &mut fake, shows).unwrap();
        assert_eq!(ran.done, if program.is_some() { 2 } else { 1 });
    }
}

#[test]
fn where_nothing_else_was_started_a_window_of_another_name_is_its() {
    for empty in [true, false] {
        let mut fake = FakePlatform::new();
        fake.set_installed(&["Paint"]);
        fake.set_program("Paint", "launcher");
        fake.brings("Paint", millis(0), window_of("MSPaint", 9), tree_of(9));
        if empty {
            fake.starts_empty();
        }
        let mut session = unbound(&fake);
        let ran = run(&mut session, &mut fake, &format!("open \"Paint\"\n{SAVE}")).unwrap();
        assert_eq!((ran.stopped.is_none(), session.bound()), (empty, empty));
    }
}

#[test]
fn a_window_that_took_the_place_of_a_splash_is_worked_in() {
    // Its real window comes 300 ms after the open, or later than the look
    // for the name lasts, or is another app's, or was there before.
    let real = window_of("Paint", 9);
    for (after, place, taken) in [
        (300, real.clone(), true),
        (2500, real, false),
        (300, window_of("Post", 9), false),
    ] {
        let (mut fake, mut session) = in_mail();
        let mut splash = tree_of(8);
        splash.children.clear();
        fake.brings("Paint", millis(0), window_of("Paint", 8), splash);
        fake.brings("Paint", millis(after), place, tree_of(9));
        fake.close_window_after(millis(200), WindowHandle(8));
        let lines = format!("open \"Paint\"\n{SAVE}\nwait 5");
        let ran = run(&mut session, &mut fake, &lines).unwrap();
        if taken {
            assert_eq!((ran.done, ran.stopped), (3, None));
            assert_eq!(fake.received(), [saved(9)]);
        } else {
            refused(ran, 1, ErrorCode::StaleRef);
            assert!(fake.received().is_empty());
            // The look had 2000 ms in all, whatever windows it was in.
            assert!(fake.slept() <= millis(2050), "{:?}", fake.slept());
        }
    }
    let (mut fake, mut session) = in_mail();
    fake.set_window(window_of("Paint", 9), tree_of(9));
    fake.brings("Paint", millis(0), window_of("Paint", 8), tree_of(8));
    fake.close_window_after(millis(200), WindowHandle(8));
    let lines = "open \"Paint\"\nwait \"nowhere\"";
    refused(
        run(&mut session, &mut fake, lines).unwrap(),
        1,
        ErrorCode::StaleRef,
    );
    assert!(fake.received().is_empty());
}

#[test]
fn an_old_window_of_the_app_does_not_take_the_place_of_a_start_up_window() {
    // The start handed over, or the old window is in front once the other
    // closed: either would do for the window an `open` brought.
    for in_front in [false, true] {
        let (mut fake, mut session) = in_mail();
        fake.set_window(window_of("Paint", 9), tree_of(9));
        fake.set_program("Paint", "Paint");
        fake.hands_over();
        let mut splash = tree_of(8);
        splash.children.clear();
        fake.brings("Paint", millis(0), window_of("Paint", 8), splash);
        fake.close_window_after(millis(200), WindowHandle(8));
        let old = Window {
            focused: in_front,
            ..window_of("Paint", 9)
        };
        fake.set_window_after(millis(200), old, tree_of(9));
        let ran = run(&mut session, &mut fake, &format!("open \"Paint\"\n{SAVE}"));
        refused(ran.unwrap(), 1, ErrorCode::StaleRef);
        assert!(fake.received().is_empty(), "in front: {in_front}");
    }
}

#[test]
fn an_open_that_failed_leaves_no_name_to_the_window_from_before_it() {
    let (mut fake, mut session) = in_mail();
    let ran = run(&mut session, &mut fake, "open \"Nowhere\"").unwrap();
    assert_eq!(ran.done, 0);
    let refused = run(&mut session, &mut fake, SAVE).unwrap_err();
    assert_eq!(refused.code, ErrorCode::StaleRef);
    assert!(fake.received().is_empty());
}

#[test]
fn a_number_is_of_the_window_before_and_fails_the_batch_whole() {
    for lines in [
        "open \"Paint\"\nclick \"Save draft\"\nclick #2",
        "open \"Paint\"\ndrag #2 \"Inbox\"",
        "open \"Paint\"\nwait \"unread\"\nclick 10,10",
    ] {
        let (mut fake, mut session) = in_mail();
        fake.brings("Paint", millis(0), window_of("Paint", 9), tree_of(9));
        let number = session.observe(&mut fake).unwrap().0;
        let ran = session.run_opening(&mut fake, number, &batch(lines), &mut only);
        let error = ran.unwrap_err();
        assert_eq!(error.code, ErrorCode::StaleRef, "{lines}");
        assert!(fake.opened().is_empty() && fake.received().is_empty());
    }
    // Before the `open` it is of the window the session has.
    let (mut fake, mut session) = in_mail();
    fake.brings("Paint", millis(0), window_of("Paint", 9), tree_of(9));
    let number = session.observe(&mut fake).unwrap().0;
    let lines = batch(&format!("click #2\nopen \"Paint\"\n{SAVE}"));
    let ran = session.run_opening(&mut fake, number, &lines, &mut only);
    assert_eq!(ran.unwrap().stopped, None);
    assert_eq!(fake.received(), [saved(0), saved(9)]);
}

#[test]
fn a_dry_run_opens_nothing_and_looks_in_no_window_for_it() {
    let (mut fake, _) = in_mail();
    let mut session = super::fixtures::session(Mode::DryRun);
    let lines = batch(&format!("open \"Paint\"\n{SAVE}"));
    let ran = session.run_opening(&mut fake, 0, &lines, &mut only);
    let said = refused(ran.unwrap(), 1, ErrorCode::StaleRef);
    assert!(said.starts_with("a dry run opens nothing"), "{said}");
}

#[test]
fn the_titles_of_the_persons_windows_are_not_told() {
    let mut fake = mail();
    fake.set_installed(&["Paint"]);
    let session = super::names_tests::timed(Mode::Drive, &fake);
    let mut session = session.on_desktop(Desktop::Person).unwrap();
    let ran = run(&mut session, &mut fake, &format!("open \"Paint\"\n{SAVE}"));
    let said = refused(ran.unwrap(), 1, ErrorCode::StaleRef);
    assert!(said.ends_with("nothing after that line was done"), "{said}");
    assert!(fake.received().is_empty());
}
