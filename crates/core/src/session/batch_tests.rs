use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use super::fixtures::{
    batch, fail_after_the_stop_key, fake, handle, run, session, session_with, stop_code,
};
use super::{BatchResult, Screen, Stop};
use crate::actions::{Key, NamedKey};
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::Received;
use crate::platform::{ElementAction, InputEvent, InputKey};

fn press(id: u64) -> Received {
    Received::Action(handle(id), ElementAction::Press)
}

#[test]
fn the_first_snapshot_is_number_one_and_each_observe_counts_up() {
    let mut fake = fake();
    let mut session = session(Mode::DryRun);

    let (number, snapshot) = session.observe(&mut fake).unwrap();
    assert_eq!(number, 1);
    assert_eq!(snapshot.element(2).unwrap().name, "Save draft");
    assert_eq!(snapshot.handle(2), Some(handle(2)));
    assert_eq!(session.observe(&mut fake).unwrap().0, 2);
}

#[test]
fn a_batch_against_the_current_snapshot_runs() {
    let mut fake = fake();
    let mut session = session(Mode::Background);
    session.observe(&mut fake).unwrap();
    let (current, _) = session.observe(&mut fake).unwrap();

    let result = session.run(&mut fake, current, &batch("click #2")).unwrap();
    assert_eq!(result.done, 1);
    assert_eq!(fake.received(), [press(2)]);
}

#[test]
fn an_older_snapshot_number_is_a_stale_ref_and_no_line_runs() {
    let mut fake = fake();
    let mut session = session(Mode::Background);
    let (old, _) = session.observe(&mut fake).unwrap();
    session.observe(&mut fake).unwrap();

    // The first line names no element and would run on its own.
    let error = session
        .run(&mut fake, old, &batch("focus #4\nclick #2"))
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert!(fake.received().is_empty());
}

#[test]
fn a_number_the_session_never_gave_is_a_stale_ref() {
    let mut fake = fake();
    let mut session = session(Mode::Drive);
    session.observe(&mut fake).unwrap();

    for wrong in [0, 2, 99] {
        let error = session
            .run(&mut fake, wrong, &batch(r#"type "hi""#))
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::StaleRef, "{wrong}");
    }
    assert!(fake.received().is_empty());
}

#[test]
fn naming_an_element_before_any_snapshot_is_a_stale_ref() {
    let mut fake = fake();
    let mut session = session(Mode::Drive);

    let error = session
        .run(&mut fake, 0, &batch("type \"hi\"\nclick #2"))
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert!(fake.received().is_empty(), "no line ran");
}

#[test]
fn a_batch_that_names_no_element_runs_before_any_snapshot() {
    let mut fake = fake();
    let mut session = session(Mode::Drive);

    let result = session.run(&mut fake, 0, &batch("key tab")).unwrap();
    assert_eq!(result.done, 1);
    let tab = InputKey::Key(Key::Named(NamedKey::Tab));
    let posted = [InputEvent::KeyDown(tab), InputEvent::KeyUp(tab)];
    assert_eq!(fake.received(), posted.map(Received::Input));
}

#[test]
fn a_failed_observe_leaves_no_current_snapshot() {
    let mut fake = fake();
    let mut session = session(Mode::Background);
    let (number, _) = session.observe(&mut fake).unwrap();

    let error = Error::new(ErrorCode::Io, "the OS said no");
    fail_after_the_stop_key(&mut fake, Mode::Background, error);
    assert_eq!(session.observe(&mut fake).unwrap_err().code, ErrorCode::Io);

    let error = session
        .run(&mut fake, number, &batch("click #2"))
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert!(fake.received().is_empty());
    assert_eq!(session.observe(&mut fake).unwrap().0, number + 1);
}

#[test]
fn a_session_with_no_window_takes_snapshot_0_again() {
    let mut fake = fake();
    let mut session = session(Mode::Background);
    session.observe(&mut fake).unwrap();
    let wait = batch("wait 1");
    let stale = session.run(&mut fake, 0, &wait).unwrap_err();
    assert_eq!(stale.code, ErrorCode::StaleRef);
    session.unbind();
    assert_eq!(session.run(&mut fake, 0, &wait).unwrap().done, 1);
}

#[test]
fn lines_run_in_order_to_the_end() {
    let mut fake = fake();
    let result = run(
        Mode::Background,
        &mut fake,
        "focus #4\nset #4 \"Sam\"\nclick #2",
    );

    assert_eq!(
        result,
        BatchResult {
            done: 3,
            stopped: None,
            dropped: 0,
            began: true,
            screen: Screen::Unchanged { looks: 3 },
            ways: Vec::new(),
            paused: None,
            notes: Box::default(),
            clips: Default::default(),
        }
    );
    assert_eq!(
        fake.received(),
        [
            Received::Action(handle(4), ElementAction::Focus),
            Received::Action(handle(4), ElementAction::SetValue("Sam".to_owned())),
            press(2),
        ]
    );
}

#[test]
fn the_first_failure_stops_the_batch_and_drops_the_rest() {
    let mut fake = fake();
    let result = run(
        Mode::Background,
        &mut fake,
        "click #2\nclick #99\nclick #2\nfocus #4",
    );

    assert_eq!(result.done, 1);
    let stop = result.stopped.unwrap();
    assert_eq!(stop.line, 2);
    assert_eq!(stop.error.code, ErrorCode::InvalidCommand);
    assert_eq!(result.dropped, 2);
    assert_eq!(
        fake.received(),
        [press(2)],
        "the dropped lines post nothing"
    );
}

#[test]
fn a_platform_error_stops_the_batch_with_its_own_code() {
    let mut fake = fake();
    let mut session = session(Mode::Background);
    let (number, _) = session.observe(&mut fake).unwrap();

    let error = Error::new(ErrorCode::PermissionMissing, "accessibility is off");
    fail_after_the_stop_key(&mut fake, Mode::Background, error.clone());
    let result = session
        .run(&mut fake, number, &batch("click #2\nclick #2"))
        .unwrap();
    assert_eq!(
        result,
        BatchResult {
            done: 0,
            stopped: Some(Stop { line: 1, error }),
            dropped: 1,
            began: false,
            screen: Screen::NotLooked,
            ways: Vec::new(),
            paused: None,
            notes: Box::default(),
            clips: Default::default(),
        }
    );
    assert!(fake.received().is_empty());
}

#[test]
fn dry_run_posts_nothing_and_says_what_would_run() {
    let paused = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&paused);
    let mut session = session_with(Mode::DryRun, Limits::default())
        .with_pause(move |time| log.borrow_mut().push(time));
    let mut fake = fake();
    let (number, _) = session.observe(&mut fake).unwrap();

    let lines = "type \"hi\"\nkey ctrl+c\nclick #2 right\ndrag #2 #6\nset #4 \"Sam\"\nwait 500";
    let result = session.run(&mut fake, number, &batch(lines)).unwrap();
    assert_eq!(
        result,
        BatchResult {
            done: 6,
            stopped: None,
            dropped: 0,
            began: false,
            screen: Screen::NotLooked,
            ways: Vec::new(),
            paused: None,
            notes: Box::default(),
            clips: Default::default(),
        }
    );
    assert!(fake.received().is_empty());
    assert!(paused.borrow().is_empty(), "a dry run does not wait");
}

#[test]
fn dry_run_stops_at_the_line_a_real_run_would_be_refused_at() {
    let mut fake = fake();
    let result = run(Mode::DryRun, &mut fake, "click #2\nclick #5\nclick #2");

    assert_eq!(result.done, 1);
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert_eq!(result.dropped, 1);
    assert!(fake.received().is_empty());
}

#[test]
fn wait_pauses_for_its_milliseconds_in_slices_and_acts_on_nothing() {
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        let paused = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&paused);
        let mut session = session_with(mode, Limits::default())
            .with_pause(move |time| log.borrow_mut().push(time));
        let mut fake = fake();

        let result = session
            .run(&mut fake, 0, &batch("wait 250\nwait 40"))
            .unwrap();
        assert_eq!(result.done, 2, "{mode:?}");
        // Between two slices the session looks at the stop key.
        assert_eq!(
            *paused.borrow(),
            [50, 50, 50, 50, 50, 40].map(Duration::from_millis)
        );
        assert!(fake.received().is_empty());
    }
}

#[test]
fn a_session_sleeps_for_real_unless_told_otherwise() {
    // Zero milliseconds, so the real sleep returns at once.
    let mut session = session_with(Mode::Background, Limits::default());
    let result = session.run(&mut fake(), 0, &batch("wait 0")).unwrap();
    assert_eq!(result.done, 1);
}
