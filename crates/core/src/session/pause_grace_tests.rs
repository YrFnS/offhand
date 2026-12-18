//! The grace in which the person's input does not pause a drive session
//! is for the hand that started the session's first batch or answered a
//! question. No other batch has one, however a caller cuts its batches.

use std::time::Duration;

use super::Session;
use super::fixtures::{batch, fake};
use super::pause_tests::{PAUSED, grace, is_paused_at, observed};
use crate::config::Drive;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{Answer, PersonWatch};

/// Two lines of three events each.
const SHORT: &str = "click #2\nclick #2";

fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A drive session with `drive` whose first batch has run with nobody at
/// the mouse or the keyboard.
fn after_a_quiet_batch(drive: &Drive) -> (FakePlatform, Session, u64) {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, drive);
    let result = session.run(&mut fake, number, &batch(SHORT)).unwrap();
    assert_eq!((result.done, result.stopped), (2, None));
    (fake, session, number)
}

/// The person's input comes one millisecond inside the grace of each of
/// 50 short batches. The first batch is the session's first, so its grace
/// excuses the input and both lines run. The second has no grace: its
/// first look, before line 1, pauses the session, and 2 lines of 100 ran.
fn input_in_the_grace_of_every_batch_pauses_the_second(grace_millis: u32) {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(grace_millis));
    let inside = millis(u64::from(grace_millis) - 1);

    fake.person().acts_after(0, inside);
    let first = session.run(&mut fake, number, &batch(SHORT)).unwrap();
    assert_eq!((first.done, first.stopped), (2, None));
    assert!(!session.paused());
    let posted = fake.received().len();

    fake.person().acts_after(0, inside);
    let second = session.run(&mut fake, number, &batch(SHORT)).unwrap();
    is_paused_at(&second, 1);
    assert_eq!((second.done, second.dropped), (0, 1));

    for _ in 2..50 {
        fake.person().acts_after(0, inside);
        let refused = session.run(&mut fake, number, &batch(SHORT)).unwrap_err();
        assert_eq!(refused.message, PAUSED);
    }
    assert_eq!(fake.received().len(), posted, "the first batch and no more");
}

#[test]
fn input_in_the_default_grace_of_every_short_batch_pauses_the_session() {
    input_in_the_grace_of_every_batch_pauses_the_second(300);
}

#[test]
fn input_in_the_longest_grace_of_every_short_batch_pauses_the_session() {
    input_in_the_grace_of_every_batch_pauses_the_second(1000);
}

#[test]
fn input_once_in_the_grace_is_excused_in_the_first_batch_and_in_no_other() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(300));
    // The hand that started the first batch comes to rest, and is not
    // seen again: the session is never paused for it.
    fake.person().acts_after(0, millis(299));
    for _ in 0..20 {
        let result = session.run(&mut fake, number, &batch(SHORT)).unwrap();
        assert_eq!((result.done, result.stopped), (2, None));
    }
    assert!(!session.paused());
    // The same input, once, in a later batch is the person at work.
    fake.person().acts_after(0, millis(299));
    let result = session.run(&mut fake, number, &batch(SHORT)).unwrap();
    is_paused_at(&result, 1);
}

#[test]
fn a_later_batch_counts_input_from_its_first_moment() {
    let (mut fake, mut session, number) = after_a_quiet_batch(&grace(300));
    let posted = fake.received().len();
    fake.person().acts_after(0, Duration::ZERO);
    let result = session.run(&mut fake, number, &batch(SHORT)).unwrap();
    is_paused_at(&result, 1);
    assert_eq!(fake.received().len(), posted, "and posts nothing");
}

#[test]
fn the_hand_that_answered_is_excused_in_a_later_batch_and_no_other_hand() {
    // `click #3` is risky, and the person says yes: one look sees nothing,
    // and the next comes after the answer. The grace runs from the answer
    // and ends at its last millisecond, as in the first batch.
    for (at, pauses) in [(299, false), (300, true)] {
        let (mut fake, mut session, number) = after_a_quiet_batch(&grace(300));
        fake.answer(Answer::Yes);
        fake.person().acts_after(1, millis(at));
        let result = session.run(&mut fake, number, &batch("click #3")).unwrap();
        assert_eq!(result.stopped.is_some(), pauses, "{at} ms after the answer");
        assert_eq!(fake.asked().len(), 1);
    }
    // Input before the question has no grace: nobody is asked.
    let (mut fake, mut session, number) = after_a_quiet_batch(&grace(300));
    fake.answer(Answer::Yes);
    fake.person().acts_after(0, millis(299));
    let result = session.run(&mut fake, number, &batch("click #3")).unwrap();
    is_paused_at(&result, 1);
    assert!(fake.asked().is_empty());
}

#[test]
fn a_resume_brings_no_grace_back() {
    let (mut fake, mut session, number) = after_a_quiet_batch(&grace(300));
    fake.person().acts_after(0, Duration::ZERO);
    let result = session.run(&mut fake, number, &batch(SHORT)).unwrap();
    is_paused_at(&result, 1);
    // It listened for the quiet time, in which the hand was seen at rest.
    session.resume(&mut fake).unwrap();
    fake.person().acts_after(0, millis(299));
    let result = session.run(&mut fake, number, &batch(SHORT)).unwrap();
    is_paused_at(&result, 1);
}

#[test]
fn what_offhand_posts_pauses_no_batch_and_the_persons_input_does() {
    let (mut fake, mut session, number) = after_a_quiet_batch(&grace(300));
    let posted = fake.received().len();
    // Thirteen events a batch, and no grace to excuse one of them.
    for _ in 0..10 {
        let lines = batch("key tab*5\nclick #2");
        let result = session.run(&mut fake, number, &lines).unwrap();
        assert_eq!((result.done, result.stopped), (2, None));
    }
    assert_eq!(fake.received().len(), posted + 130);
    assert!(!session.paused());
    fake.person().acts_after(0, Duration::ZERO);
    let result = session.run(&mut fake, number, &batch(SHORT)).unwrap();
    is_paused_at(&result, 1);
}

#[test]
fn a_move_that_does_not_count_is_all_the_setting_lets_pass() {
    let still = Drive {
        pause_on_move: false,
        ..grace(300)
    };
    let (mut fake, mut session, number) = after_a_quiet_batch(&still);
    // What this watch reports is a key, a button or the wheel: a move of
    // the pointer alone it was told to leave out.
    fake.person().acts_after(0, Duration::ZERO);
    let result = session.run(&mut fake, number, &batch(SHORT)).unwrap();
    is_paused_at(&result, 1);
    let watched = [PersonWatch::Start { moves: false }, PersonWatch::End];
    assert_eq!(fake.person().asked(), [watched, watched].concat());
}
