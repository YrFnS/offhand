//! The session times the look for a change after a batch on its clock, and
//! says when it did not look.

use std::time::Duration;

use super::Session;
use super::fixtures::{batch, fake, session_with, tree_with, window};
use crate::config::Limits;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;

const fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A session in `mode` that has observed `fake`, whose sleep and clock are
/// the fake desktop's.
fn observed(mode: Mode, fake: &mut FakePlatform) -> (Session, u64) {
    let session = session_with(mode, Limits::default()).with_pause(fake.sleeper());
    let mut session = session.with_clock(fake.clock());
    let number = session.observe(fake).unwrap().0;
    (session, number)
}

#[test]
fn the_look_after_a_batch_takes_the_time_its_pauses_make_up() {
    for (shows_after, took) in [(0, 0), (150, 150), (301, 300)] {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Background, &mut fake);
        let changed = tree_with("To", |to| to.value = Some("ana".to_owned()));
        fake.set_window_after(millis(shows_after), window(), changed);
        assert_eq!(session.responded(), None);
        let before = session.now();
        session.run(&mut fake, number, &batch("click #2")).unwrap();
        assert_eq!(session.responded(), Some(millis(took)), "{shows_after}");
        assert_eq!(session.now() - before, millis(took));
    }
}

#[test]
fn a_batch_that_does_not_look_says_so_and_forgets_the_last_look() {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Background, &mut fake);
    session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert!(session.responded().is_some());
    // A pause acts on nothing, so the batch does not look.
    session.run(&mut fake, number, &batch("wait 10")).unwrap();
    assert_eq!(session.responded(), None);
    // Nor does one that fails as a whole.
    session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert!(
        session
            .run(&mut fake, number + 1, &batch("click #2"))
            .is_err()
    );
    assert_eq!(session.responded(), None);
    // Nor a dry run.
    let (mut dry, number) = observed(Mode::DryRun, &mut fake);
    dry.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!(dry.responded(), None);
}
