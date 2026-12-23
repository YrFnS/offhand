//! Two sessions of one server: what one of them sees or counts holds for
//! the other, and their snapshots never have the same number.

use std::time::{Duration, Instant};

use super::fixtures::{batch, fake, session, session_with};
use super::{HALTED, OVERTAKEN, Session, Side};
use crate::config::{Limits, Safety};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;

/// The session on the person's desktop, in `mode`, and the one on the
/// agent's own, each with the screen it reads and the number it gave.
fn pair(mode: Mode) -> [(Session, FakePlatform, u64); 2] {
    let modes = [mode, Mode::Background];
    let mut sides = Side::pair().into_iter().zip(modes);
    [(), ()].map(|()| {
        let (side, mode) = sides.next().unwrap();
        // The order counts for nobody: the side stays with other settings.
        let session = session(mode).with_side(side);
        let mut session = session.with_confirmation(&Safety::default());
        let mut fake = fake();
        let number = session.observe(&mut fake).unwrap().0;
        (session, fake, number)
    })
}

#[test]
fn a_number_says_which_of_the_two_sessions_it_is_of() {
    let [(mut person, mut one, first), (mut own, mut two, second)] = pair(Mode::Background);
    assert_eq!((first, second), (1, 2));
    assert_eq!(person.observe(&mut one).unwrap().0, 3);
    assert_eq!(own.observe(&mut two).unwrap().0, 4);
    for number in 0..9 {
        let of = [Desktop::Own, Desktop::Person][usize::from(number % 2 == 1)];
        assert_eq!(Side::of(number), of, "{number}");
    }
    // The number after a change counts on in the same way, and no number
    // of the one is good for the other.
    let mut tree = super::fixtures::tree();
    tree.children[0].name = "Save".to_owned();
    super::fixtures::show(&mut one, tree);
    assert_eq!(person.settle(&mut one).unwrap().number, 5);
    for (session, fake, wrong) in [(&mut person, &mut one, 4), (&mut own, &mut two, 5)] {
        let error = session.run(fake, wrong, &batch("click #2")).unwrap_err();
        assert_eq!(error.code, ErrorCode::StaleRef);
        assert!(fake.received().is_empty());
    }
    // A session that is alone counts one by one.
    let mut alone = session(Mode::Background);
    let numbers = [1, 2, 3].map(|_| alone.observe(&mut one).unwrap().0);
    assert_eq!(numbers, [1, 2, 3]);
}

#[test]
fn the_two_have_one_budget_of_lines() {
    let limits = Limits {
        session_lines: 3,
        ..Limits::default()
    };
    let mut sessions = Side::pair().map(|side| {
        let session = session_with(Mode::Background, limits.clone()).with_pause(|_| {});
        session.with_side(side)
    });
    let mut fake = fake();
    let mut run = |of: usize, lines: &str| {
        let session = &mut sessions[of];
        let number = session.observe(&mut fake).unwrap().0;
        let ran = session.run(&mut fake, number, &batch(lines)).unwrap();
        (ran.done, ran.stopped.map(|stop| stop.error.code))
    };
    assert_eq!(run(0, "wait 1\nwait 1"), (2, None));
    assert_eq!(run(1, "wait 1\nwait 1"), (1, Some(ErrorCode::Refused)));
    assert_eq!(run(0, "wait 1"), (0, Some(ErrorCode::Refused)));
    assert!(sessions.iter().all(Session::used_up));
}

#[test]
fn the_stop_key_one_of_them_saw_stops_both() {
    for saw in [0, 1] {
        let mut both = pair(Mode::Background);
        // Only the watch of this one reports the two presses.
        let (session, fake, _) = &mut both[saw];
        fake.press(&[Instant::now(); 2]);
        assert!(session.may_act(fake).is_err());
        for (session, fake, number) in &mut both {
            assert!(session.stopped());
            let error = session.run(fake, *number, &batch("click #2")).unwrap_err();
            assert_eq!(error.code, ErrorCode::Refused);
            assert!(error.message.contains("the stop key"), "{error}");
            assert!(session.observe(fake).is_err(), "it is not lifted");
            assert!(fake.received().is_empty());
        }
    }
}

#[test]
fn a_stop_made_while_a_batch_waits_ends_it_and_the_callers_own_is_lifted() {
    for by_key in [false, true] {
        let [(_, mut fake, _), _] = pair(Mode::Background);
        let [other, side] = Side::pair();
        let (stops, call) = (other.clone(), side.clone());
        let session = session(Mode::Background).with_pause(move |_| {
            if by_key {
                stops.stop_by_key();
            } else {
                stops.halt();
            }
        });
        let mut session = session.with_side(side);
        let number = session.observe(&mut fake).unwrap().0;
        let ran = session.run(&mut fake, number, &batch("wait 10000\nclick #2"));
        let stop = ran.unwrap().stopped.unwrap();
        assert_eq!((stop.line, stop.error.code), (1, ErrorCode::Refused));
        assert_eq!(stop.error.message == HALTED, !by_key, "{stop:?}");
        assert!(fake.received().is_empty());
        other.lift();
        call.answers(other.stops());
        let again = session.run(&mut fake, number, &batch("click #2"));
        assert_eq!(again.is_ok(), !by_key, "nothing lifts the person's stop");
        assert_eq!(fake.received().is_empty(), by_key);
    }
}

#[test]
fn lines_of_a_call_from_before_a_stop_never_run_whatever_lifts_it() {
    let [other, side] = Side::pair();
    let call = side.clone();
    let mut session = session(Mode::Background).with_side(side);
    let mut fake = fake();
    let number = session.observe(&mut fake).unwrap().0;
    for _ in 0..3 {
        let sent = other.stops();
        other.halt();
        other.lift();
        call.answers(sent);
        assert!(!other.halted());
        let ran = session.run(&mut fake, number, &batch("click #2")).unwrap();
        assert_eq!(ran.stopped.unwrap().error.message, OVERTAKEN);
        assert_eq!(fake.received().len(), 0);
    }
    call.answers(other.stops());
    let ran = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!((ran.done, fake.received().len()), (1, 1));
}

#[test]
fn a_press_the_one_posted_is_not_the_persons_to_the_other() {
    let [(person, mut one, number), (mut own, mut two, _)] = pair(Mode::Drive);
    // The watch of the other sees the keyboard too, and is asked only once
    // all of it is past: two stretches of own presses, and one between.
    // Each press is stamped in the pause after its post: after the key went
    // down, and, left out here, after it went up.
    let millis = |millis: u32| Duration::from_millis(u64::from(millis));
    let pace = millis(Safety::default().stop_pace_millis);
    let (stamp, stamps) = std::sync::mpsc::channel();
    let mut person = person.with_pause(move |time| {
        if time == pace {
            stamp.send(Instant::now()).unwrap();
        }
    });
    for _ in 0..2 {
        let ran = person.run(&mut one, number, &batch("key esc*2")).unwrap();
        assert_eq!(ran.stopped, None);
        std::thread::sleep(millis(Safety::default().stop_settle_millis + 60));
    }
    let posted: Vec<Instant> = stamps.try_iter().step_by(2).collect();
    assert_eq!(posted.len(), 4);
    two.press(&posted);
    assert!(own.may_act(&mut two).is_ok(), "they were offhand's own");
    // Two more are the person's, and stop both.
    two.press(&[Instant::now(); 2]);
    assert!(own.may_act(&mut two).is_err());
    assert!(own.stopped() && person.stopped());
}
