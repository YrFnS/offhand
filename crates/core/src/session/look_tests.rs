//! `wait "text"`: the window read until a text is there, or is not.

use super::fixtures::{batch, fake, fake_with, handle, show, tree, tree_with, window};
use super::names_tests::{millis, timed};
use super::stop_key_tests::{is_stopped_at, moments, quiet};
use super::{BatchResult, Screen};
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
    for mode in [Mode::Background, Mode::Drive] {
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
