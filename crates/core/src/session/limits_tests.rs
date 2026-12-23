//! The limits on what one line and one session may ask for.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use super::Session;
use super::fixtures::{
    MODES, batch, fake, fake_with, session_with, stop_code, tree_focused_on, tree_with,
};
use crate::config::Limits;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::InputEvent;
use crate::platform::fake::Received;

/// Small limits, so a test reaches each one in a few characters.
fn limits() -> Limits {
    Limits {
        wait_millis: 100,
        key_repeats: 3,
        type_chars: 5,
        set_chars: 5,
        scroll_steps: 6,
        session_lines: 2,
        ..Limits::default()
    }
}

fn limited(mode: Mode) -> Session {
    session_with(mode, limits()).with_pause(|_| {})
}

/// Expects `line` to stop a batch in every mode as an invalid command
/// whose message names `setting`, with nothing asked of the platform.
fn is_over(line: &str, setting: &str) {
    for mode in MODES {
        let mut fake = fake();
        let lines = batch(&format!("{line}\nwait 1"));
        let result = limited(mode).run(&mut fake, 0, &lines).unwrap();

        let error = result.stopped.expect("the line stops").error;
        // The code a batch of too many lines gets.
        assert_eq!(error.code, ErrorCode::InvalidCommand, "{mode:?}: {line}");
        assert!(error.message.contains(setting), "{}", error.message);
        assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}: {line}");
        assert!(fake.received().is_empty(), "{mode:?}: {line}");
    }
}

/// Expects `line` to run in drive mode and in a dry run.
fn is_within(line: &str) {
    for mode in [Mode::DryRun, Mode::Drive] {
        let result = limited(mode).run(&mut fake(), 0, &batch(line)).unwrap();
        assert_eq!(result.stopped, None, "{mode:?}: {line}");
    }
}

#[test]
fn a_wait_may_last_as_long_as_its_limit_and_no_longer() {
    is_within("wait 100");
    is_over("wait 101", "limits.wait_millis");

    let paused = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&paused);
    let mut session = session_with(Mode::Background, limits())
        .with_pause(move |time| log.borrow_mut().push(time));
    let lines = batch("wait 100\nwait 101");
    let result = session.run(&mut fake(), 0, &lines).unwrap();
    assert_eq!(result.done, 1);
    // One `wait 100`, slept in the slices between looks at the stop key.
    assert_eq!(*paused.borrow(), [Duration::from_millis(50); 2]);
}

#[test]
fn a_key_may_repeat_as_often_as_its_limit_and_no_more() {
    is_within("key tab*3");
    is_over("key tab*4", "limits.key_repeats");
    // Each press of the line is counted on its own.
    is_within("key a*3 tab*3");
    is_over("key tab a*4", "limits.key_repeats");
}

#[test]
fn a_type_line_may_send_as_many_characters_as_its_limit_and_no_more() {
    // Five characters in six bytes.
    is_within(r#"type "héllo""#);
    is_over(r#"type "héllo!""#, "limits.type_chars");
}

#[test]
fn a_scroll_may_ask_for_as_many_steps_as_its_limit_and_no_more() {
    // Drive mode scrolls only on an element, and an element needs a
    // snapshot.
    for mode in [Mode::DryRun, Mode::Drive] {
        let mut fake = fake();
        let mut session = limited(mode);
        let number = session.observe(&mut fake).unwrap().0;
        let lines = batch("scroll #6 down 6");
        let result = session.run(&mut fake, number, &lines).unwrap();
        assert_eq!(result.stopped, None, "{mode:?}");
    }
    // A dry run still takes a scroll that names no place.
    let lines = batch("scroll down 6");
    let result = limited(Mode::DryRun).run(&mut fake(), 0, &lines).unwrap();
    assert_eq!(result.stopped, None);
    is_over("scroll down 7", "limits.scroll_steps");
}

#[test]
fn a_set_line_may_put_in_as_many_characters_as_its_limit_and_no_more() {
    for mode in MODES {
        let mut fake = fake();
        let mut session = session_with(
            mode,
            Limits {
                session_lines: 9,
                ..limits()
            },
        );
        let (number, _) = session.observe(&mut fake).unwrap();

        // Five characters in six bytes, into the field "To".
        let within = batch(r#"set #4 "héllo""#);
        let result = session.run(&mut fake, number, &within).unwrap();
        assert_eq!(result.stopped, None, "{mode:?}");

        let over = batch(r#"set #4 "héllo!""#);
        let result = session.run(&mut fake, number, &over).unwrap();
        let error = result.stopped.expect("the line stops").error;
        assert_eq!(error.code, ErrorCode::InvalidCommand, "{mode:?}");
        assert!(
            error.message.contains("limits.set_chars"),
            "{}",
            error.message
        );
    }
}

#[test]
fn a_set_line_that_types_obeys_the_limit_of_type_too() {
    let field = tree_with("To", |field| {
        (field.capabilities.set_value, field.capabilities.typed) = (false, true);
    });
    for (type_chars, set_chars, over) in [
        (5, 5, None),
        (4, 5, Some("limits.type_chars")),
        (5, 4, Some("limits.set_chars")),
    ] {
        let limits = Limits {
            type_chars,
            set_chars,
            ..limits()
        };
        for line in [r#"set #4 "héllo""#, r#"set "To" "héllo""#] {
            let mut fake = fake_with(field.clone());
            let mut session = session_with(Mode::DryRun, limits.clone());
            let (number, _) = session.observe(&mut fake).unwrap();
            let result = session.run(&mut fake, number, &batch(line)).unwrap();
            let stopped = result.stopped.map(|stopped| stopped.error);
            assert_eq!(stopped.is_some(), over.is_some(), "{line}: {stopped:?}");
            if let (Some(error), Some(setting)) = (stopped, over) {
                assert_eq!(error.code, ErrorCode::InvalidCommand);
                assert!(error.message.contains(setting), "{}", error.message);
            }
        }
    }
}

#[test]
fn a_line_over_its_limit_is_stopped_before_the_screen_is_read() {
    // Focus is on the password field, which the gate would stop.
    let mut fake = fake_with(tree_focused_on("Password"));
    let lines = batch(r#"type "hunter2""#);
    let result = limited(Mode::Drive).run(&mut fake, 0, &lines).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::InvalidCommand));
}

#[test]
fn the_default_limits_are_the_configured_ones() {
    let mut session = session_with(Mode::DryRun, Limits::default());
    let long = format!("type \"{}\"", "a".repeat(10_000));
    let lines = batch(&format!("wait 10000\nkey tab*50\n{long}"));
    let result = session.run(&mut fake(), 0, &lines).unwrap();
    assert_eq!((result.done, result.stopped), (3, None));
}

#[test]
fn a_session_runs_as_many_lines_as_its_limit_and_no_more() {
    for mode in MODES {
        let mut fake = fake();
        let mut session = limited(mode);

        let result = session.run(&mut fake, 0, &batch("wait 1")).unwrap();
        assert_eq!((result.done, result.stopped), (1, None), "{mode:?}");
        assert!(!session.used_up(), "{mode:?}");

        // The first line here is the last the session may take: the next
        // is refused and the one after it dropped.
        let lines = batch("wait 1\ntype \"a\"\nwait 1");
        let result = session.run(&mut fake, 0, &lines).unwrap();
        assert_eq!((result.done, result.dropped), (1, 1), "{mode:?}");
        let stop = result.stopped.unwrap();
        assert_eq!((stop.line, stop.error.code), (2, ErrorCode::Refused));
        assert!(
            stop.error.message.contains("limits.session_lines"),
            "{}",
            stop.error.message
        );

        // It stays spent.
        assert!(session.used_up(), "{mode:?}");
        let result = session.run(&mut fake, 0, &batch("wait 1")).unwrap();
        assert_eq!(stop_code(&result), Some(ErrorCode::Refused), "{mode:?}");
        assert_eq!(result.done, 0, "{mode:?}");
        assert!(fake.received().is_empty(), "{mode:?}");
    }
}

#[test]
fn a_line_that_was_stopped_counts_toward_the_session_limit() {
    let mut fake = fake();
    let mut session = limited(Mode::Drive);

    // Over its own limit, so it is stopped; it is still a line taken up.
    let result = session.run(&mut fake, 0, &batch("wait 101")).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::InvalidCommand));

    let lines = batch("type \"a\"\ntype \"b\"");
    let result = session.run(&mut fake, 0, &lines).unwrap();
    assert_eq!(result.done, 1);
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    let typed = Received::Input(InputEvent::Text("a".to_owned()));
    assert_eq!(fake.received(), [typed]);
}
