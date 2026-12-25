//! Which batch says that the session is now paused, and why it is.

use std::time::Duration;

use super::fixtures::{batch, fake};
use super::pause_tests::{grace, is_paused_at, observed};
use super::stop_key_tests::{moments, quiet};
use crate::error::ErrorCode;
use crate::modes::Mode;

#[test]
fn a_watch_that_misses_what_offhand_posts_pauses_the_session() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(300));
    // The first click takes three events.
    fake.person().misses_after(3);
    let lines = batch("click #2\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    let stop = result.stopped.as_ref().expect("the batch stopped");
    assert_eq!((stop.line, stop.error.code), (2, ErrorCode::Io));
    assert_eq!(stop.error.message, "the watch did not see the input");
    let blind = "the watch for the person's own mouse and keyboard did not see input that \
                 offhand posted, so it would not see theirs, as while a window of a program run \
                 as administrator is in front. The session is paused and runs no line until the \
                 person says it may go on";
    assert!(session.paused());
    assert_eq!(result.pause_untold(), Some(blind));
    let received = fake.received().len();
    let again = session.run(&mut fake, number, &lines).unwrap_err();
    assert_eq!((again.code, &*again.message), (ErrorCode::Refused, blind));
    assert!(session.held_by_pause(&again));
    assert_eq!(fake.received().len(), received, "and posts nothing");

    // A resume lifts it, and the next pause is told as what it is.
    session.resume(&mut fake).unwrap();
    fake.person().acts_after(0, Duration::ZERO);
    let result = session.run(&mut fake, number, &lines).unwrap();
    is_paused_at(&result, 1);
}

#[test]
fn an_auto_session_whose_watch_misses_goes_on_behind() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Auto, &mut fake, &grace(0));
    fake.person().misses_after(0);
    let result = session.run(&mut fake, number, &batch("key tab")).unwrap();
    let why = result.pause_untold().expect("paused");
    assert!(why.ends_with("any other line still runs"), "{why}");
    let held = session.run(&mut fake, number, &batch("key tab")).unwrap();
    assert_eq!(held.stopped.expect("held").error.message, why);
    // It was told, and is not told again by a batch that did not pause it.
    assert_eq!(held.paused, None);
}

#[test]
fn a_batch_that_paused_nobody_or_was_stopped_says_nothing_of_a_pause() {
    let mut calm = fake();
    let (mut session, number) = observed(Mode::Drive, &mut calm, &grace(0));
    let result = session.run(&mut calm, number, &batch("click #2")).unwrap();
    assert_eq!(result.paused, None);
    // The stop key outranks the pause that its first press made.
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(0));
    fake.person().acts_after(2 + 2, Duration::ZERO);
    quiet(&mut fake, 2 + 3);
    fake.press(&moments([0, 300]));
    let lines = batch("key ctrl+a*3");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert!(session.stopped() && session.paused());
    assert_eq!(result.paused, None);
}
