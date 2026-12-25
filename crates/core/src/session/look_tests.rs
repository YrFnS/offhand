//! `wait "text"`: the window read until a text is there, or is not.

use super::fixtures::{
    batch, fake, fake_with, handle, session_with, show, tree, tree_with, window,
};
use super::names_tests::{millis, timed};
use super::own_input_tests::{observed, posted, text};
use super::stop_key_tests::{is_stopped_at, moments, quiet};
use super::{BatchResult, Screen};
use crate::config::{Drive, Limits};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{ElementAction, RawElement};

/// `tree()` with `value` in the text at its end.
fn loaded(value: &str) -> RawElement {
    tree_with("3 unread", |text| text.value = Some(value.to_owned()))
}

fn run(fake: &mut FakePlatform, lines: &str) -> BatchResult {
    let mut session = timed(Mode::Background, fake);
    session.run(fake, 0, &batch(lines)).unwrap()
}

fn error(fake: &mut FakePlatform, lines: &str) -> Error {
    run(fake, lines).stopped.expect("the line stops").error
}

#[test]
fn a_text_that_is_there_already_costs_no_time() {
    for line in [
        r#"wait "3 unread""#,
        // In a part of a value, in any case.
        r#"wait "LOADED in""#,
        r#"wait "nowhere" gone"#,
        r#"wait "3 unread" 0"#,
    ] {
        let mut fake = fake_with(loaded("loaded in 3 s"));
        let ran = run(&mut fake, line);
        assert_eq!((ran.done, ran.stopped), (1, None), "{line}");
        assert_eq!(fake.slept(), millis(0), "{line}");
    }
}

#[test]
fn it_ends_when_the_text_comes_and_the_next_line_runs() {
    let mut fake = fake();
    fake.set_window_after(millis(700), window(), loaded("loaded"));
    let ran = run(&mut fake, "wait \"loaded\"\nclick \"Save draft\"");
    assert_eq!((ran.done, ran.stopped), (2, None));
    assert_eq!(fake.slept(), millis(700));
    let press = Received::Action(handle(2), ElementAction::Press);
    assert_eq!(fake.received(), [press]);
}

#[test]
fn it_ends_when_the_text_is_gone() {
    let mut fake = fake_with(loaded("Loading"));
    fake.set_window_after(millis(300), window(), tree());
    assert_eq!(run(&mut fake, r#"wait "loading" gone 5000"#).stopped, None);
    assert_eq!(fake.slept(), millis(300));
}

#[test]
fn a_text_is_not_gone_while_the_web_page_is_not_there() {
    // A browser's window whose page is not in what was read, and whose page
    // then comes with the text or without it.
    let missing = || {
        let mut window = tree();
        window.state.page_unread = true;
        window
    };
    let line = r#"wait "loading" gone 500"#;
    let mut fake = fake_with(missing());
    let stop = error(&mut fake, line);
    assert_eq!(stop.code, ErrorCode::StaleRef);
    assert_eq!(
        stop.message,
        "the text \"loading\" can still be in the web page, which was not there to read, after \
         500 ms"
    );
    assert_eq!(fake.slept(), millis(500));
    // A part of the window that was read has it.
    let stop = error(&mut fake, r#"wait "3 unread" gone 200"#);
    assert!(stop.message.contains("was still there"), "{stop:?}");

    let mut fake = fake_with(missing());
    fake.set_window_after(millis(300), window(), tree());
    assert_eq!(run(&mut fake, line).stopped, None);
    assert_eq!(fake.slept(), millis(300), "gone once the page is there");
    // A wait for a text to come is what it was.
    let mut fake = fake_with(missing());
    assert_eq!(run(&mut fake, r#"wait "3 unread""#).stopped, None);
}

#[test]
fn a_text_is_not_gone_while_columns_are_not_read() {
    let part = || tree_with("3 unread", |row| row.state.columns_unread = true);
    let mut fake = fake_with(part());
    let stop = error(&mut fake, r#"wait "apples" gone 200"#);
    assert_eq!(stop.code, ErrorCode::StaleRef);
    assert_eq!(
        stop.message,
        "the text \"apples\" can still be in rows whose columns were not read, after 200 ms"
    );
    // One that is seen is said to be there.
    let stop = error(&mut fake, r#"wait "3 unread" gone 200"#);
    assert!(stop.message.contains("was still there"), "{stop:?}");

    let mut fake = fake_with(part());
    fake.set_window_after(millis(300), window(), tree());
    assert_eq!(run(&mut fake, r#"wait "apples" gone 5000"#).stopped, None);
    assert_eq!(fake.slept(), millis(300));
}

#[test]
fn when_time_runs_out_the_line_fails_and_the_batch_stops() {
    let mut fake = fake();
    let ran = run(&mut fake, "wait \"loaded\" 250\nclick \"Save draft\"");
    assert_eq!((ran.done, ran.dropped), (0, 1));
    let stop = ran.stopped.unwrap();
    assert_eq!(stop.error.code, ErrorCode::StaleRef);
    assert_eq!(
        stop.error.message,
        "the text \"loaded\" was not seen after 250 ms"
    );
    assert_eq!(fake.slept(), millis(250));
    assert!(fake.received().is_empty());

    // With no time it is the longest a `wait` may be.
    let mut fake = super::fixtures::fake();
    let said = error(&mut fake, r#"wait "3 unread" gone"#).message;
    assert_eq!(said, "the text \"3 unread\" was still there after 10000 ms");
    let said = error(&mut fake, r#"wait "x" 10001"#);
    assert_eq!(said.code, ErrorCode::InvalidCommand);
}

#[test]
fn a_slow_window_is_read_for_no_longer_than_the_line_may_wait() {
    // How long one read takes, the time the line has, and when it ends.
    for (read, most, ends) in [
        (60, 1000, 1000),
        (300, 1000, 1000),
        (499, 1000, 1000),
        // With no time for a second read before the end, one after it.
        (700, 1000, 1700),
        (900, 0, 900),
    ] {
        let mut fake = fake();
        fake.reads_in(millis(read));
        let stop = error(&mut fake, &format!("wait \"never\" {most}"));
        assert_eq!(stop.code, ErrorCode::StaleRef);
        assert_eq!(fake.slept(), millis(ends), "{read} of {most}");
    }
}

#[test]
fn a_password_is_never_looked_into() {
    let filled = tree_with("Password", |field| field.value = Some("hunter2".to_owned()));
    let said = error(&mut fake_with(filled.clone()), r#"wait "hunter2" 0"#);
    assert_eq!(said.code, ErrorCode::StaleRef);
    // So it cannot be told from one that is not there.
    let ran = run(&mut fake_with(filled), r#"wait "hunter2" gone 0"#);
    assert_eq!(ran.stopped, None);
}

#[test]
fn the_persons_stop_ends_it_within_a_tenth_of_a_second() {
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        let mut fake = fake();
        let mut session = timed(mode, &fake);
        session.observe(&mut fake).unwrap();
        quiet(&mut fake, 4);
        let before = fake.slept();
        fake.press(&moments([0, 300]));
        let ran = session.run(&mut fake, 1, &batch(r#"wait "never""#));
        is_stopped_at(&ran.unwrap(), 1);
        // Four looks went by before the press, at most one sleep each.
        assert!(fake.slept() - before <= millis(400), "{:?}", fake.slept());
        assert!(session.stopped());
    }
}

#[test]
fn the_persons_own_input_ends_it_in_drive_mode() {
    // One look before the line, then two while it rests.
    let mut fake = fake();
    let mut session = timed(Mode::Drive, &fake).with_person(&Drive {
        pause_grace_millis: 0,
        ..Drive::default()
    });
    session.observe(&mut fake).unwrap();
    fake.person().acts_after(3, millis(0));
    let ran = session.run(&mut fake, 1, &batch(r#"wait "never""#));
    let stop = ran.unwrap().stopped.expect("the line stops");
    assert_eq!(stop.error.code, ErrorCode::Refused);
    assert!(session.paused());
    // Then the stop key has its time, 650 ms, of the 10 s the line had.
    assert!(fake.slept() <= millis(800), "{:?}", fake.slept());
}

/// `tree()` in which "Save draft" is another button than before, as in a
/// dialog that came in front.
fn covered() -> RawElement {
    let mut root = tree();
    root.children[0].name = "Covered".to_owned();
    let mut save = tree().children[0].clone();
    save.handle = handle(90);
    root.children.push(save);
    root
}

#[test]
fn a_name_after_a_line_that_acted_is_looked_up_once_the_window_rests() {
    let pressed = |id| Received::Action(handle(id), ElementAction::Press);
    let reached = |after: u64, lines: &str| {
        let mut fake = fake();
        let mut session = timed(Mode::Background, &fake);
        let number = session.observe(&mut fake).unwrap().0;
        fake.set_window_after(millis(after), window(), covered());
        let ran = session.run(&mut fake, number, &batch(lines)).unwrap();
        assert_eq!(ran.stopped, None, "{lines}");
        (fake.received().last().cloned(), fake.slept())
    };
    let lines = "set \"To\" \"x\"\nclick \"Save draft\"";
    // Reads at 0, 150 and 300 ms, of which the last two are the same.
    assert_eq!(reached(100, lines), (Some(pressed(90)), millis(300)));
    // Later than that no rest tells, and a text that only it has does.
    assert_eq!(reached(400, lines).0, Some(pressed(2)));
    let lines = "set \"To\" \"x\"\nwait \"covered\"\nclick \"Save draft\"";
    assert_eq!(reached(400, lines).0, Some(pressed(90)));
}

#[test]
fn the_rest_before_a_name_costs_one_quiet_time_and_a_number_costs_none() {
    for (lines, slept) in [
        ("click #2\nclick #2\nclick #2", 0),
        ("click #2\nclick \"Save draft\"", 150),
        // One rest for each line that acted, and none for a `wait`.
        ("click #2\nwait \"unread\"\nclick \"Save draft\"", 150),
        (
            "click \"Save draft\"\nset \"To\" \"a\"\nclick \"Save draft\"",
            300,
        ),
        ("wait \"unread\"\nclick \"Save draft\"", 0),
    ] {
        let mut fake = fake();
        // One look for a change after the batch, which rests for none.
        let limits = Limits {
            change_looks: 1,
            ..Limits::default()
        };
        let session = session_with(Mode::Background, limits).with_pause(fake.sleeper());
        let mut session = session.with_clock(fake.clock());
        let number = session.observe(&mut fake).unwrap().0;
        let ran = session.run(&mut fake, number, &batch(lines)).unwrap();
        assert_eq!(ran.stopped, None, "{lines}");
        assert_eq!(fake.slept(), millis(slept), "{lines}");
    }
}

#[test]
fn text_after_a_tab_is_judged_in_the_window_as_it_was_last_read() {
    // The app built its field anew since the caller was shown it, so the
    // handle of then is no element's.
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    show(&mut fake, tree_with("To", |to| to.handle = handle(94)));
    let lines = batch("focus \"To\"\ntype \"a\\tb\"");
    let ran = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((ran.done, ran.stopped), (2, None));
    assert_eq!(posted(&fake), [text(94, "a\t"), text(94, "b")]);
}

#[test]
fn a_read_that_fails_is_tried_again_and_a_window_that_is_gone_is_not() {
    let mut fake = fake();
    let mut session = timed(Mode::Background, &fake);
    session.observe(&mut fake).unwrap();
    super::fixtures::fail_after_the_stop_key(
        &mut fake,
        Mode::Background,
        Error::new(ErrorCode::Io, "busy"),
    );
    // Not read is not gone.
    let ran = session.run(&mut fake, 1, &batch(r#"wait "Save" gone 150"#));
    let said = ran.unwrap().stopped.unwrap().error.message;
    assert!(said.contains("was still there"), "{said}");

    fake.close_window_after(fake.slept() + millis(100), window().handle);
    let ran = session.run(&mut fake, 1, &batch(r#"wait "Save" gone"#));
    let stop = ran.unwrap().stopped.unwrap();
    assert_eq!(stop.error.code, ErrorCode::StaleRef);
    assert!(fake.slept() < millis(1000));
}

#[test]
fn a_dry_run_waits_for_nothing() {
    let mut fake = fake();
    let mut session = timed(Mode::DryRun, &fake);
    let ran = session
        .run(&mut fake, 0, &batch(r#"wait "never""#))
        .unwrap();
    assert_eq!((ran.done, ran.stopped), (1, None));
    assert_eq!(fake.slept(), millis(0));
}

#[test]
fn a_batch_that_read_a_change_says_so_without_another_look() {
    let mut fake = fake();
    let mut session = timed(Mode::Background, &fake);
    session.observe(&mut fake).unwrap();
    show(&mut fake, loaded("loaded"));
    let ran = session.run(&mut fake, 1, &batch(r#"wait "loaded""#));
    assert_eq!(ran.unwrap().screen, Screen::Changed { looks: 1 });
}

/// Neither a page its browser keeps to itself nor the rest of a window that
/// is too much for one read was looked at, so nothing in it is gone.
#[test]
fn a_text_is_not_gone_while_a_part_of_the_window_is_not_read() {
    for (cut, said) in [(false, "web page"), (true, "too much for one read")] {
        let mut part = tree();
        part.state.elements_unread = cut;
        part.state.page_withheld = !cut;
        let stop = error(&mut fake_with(part), r#"wait "loading" gone 200"#);
        assert_eq!(stop.code, ErrorCode::StaleRef);
        assert!(stop.message.contains(said), "{}", stop.message);
    }
}
