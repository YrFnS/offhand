//! A press of the stop key that offhand posts itself is not the person's.

use std::cell::RefCell;
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use super::fixtures::{batch, fake, session, session_with};
use super::stop_key::StopKey;
use super::stop_key_tests::{is_cut_at, is_stopped_at, quiet, watching};
use super::{BatchResult, Screen, Session};
use crate::actions::{Key, NamedKey};
use crate::config::{Limits, Safety};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{InputEvent, InputKey};

const ESC: InputKey = InputKey::Key(Key::Named(NamedKey::Escape));
const TAB: InputKey = InputKey::Key(Key::Named(NamedKey::Tab));
const ESC_DOWN: Received = Received::Input(InputEvent::KeyDown(ESC));
const ESC_UP: Received = Received::Input(InputEvent::KeyUp(ESC));

/// How long after offhand posts the stop key this desktop's watch stamps
/// the press: less than the default settle time.
const LAG: Duration = Duration::from_millis(20);

/// A drive session with `safety`, on a desktop whose watch counts the keys
/// offhand posts. It has observed, so the watch has started.
fn on_a_desktop_that_counts_its_keys(safety: &Safety) -> (FakePlatform, Session, u64) {
    let mut fake = fake();
    fake.echo(LAG);
    let mut session = session(Mode::Drive).with_confirmation(safety);
    let number = session.observe(&mut fake).unwrap().0;
    (fake, session, number)
}

/// Runs `key esc*2` and a click in drive mode while the watch reports
/// `late`, two presses, at the look before the second event: the first Esc
/// is down by then.
fn two_presses_reported_midway(late: Instant) -> (BatchResult, FakePlatform) {
    let mut fake = fake();
    let (mut session, number) = watching(Mode::Drive, &mut fake);
    quiet(&mut fake, 3);
    fake.press(&[late, late]);
    let lines = batch("key esc*2\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    (result, fake)
}

/// A stop key with this settle time, whose watch has started.
fn stop_key(fake: &mut FakePlatform, stop_settle_millis: u32) -> StopKey {
    let safety = Safety {
        stop_settle_millis,
        ..Safety::default()
    };
    let mut stop_key = StopKey::from_settings(&safety);
    stop_key.check(fake).unwrap();
    stop_key
}

/// Posts `key` going down, and returns a moment during the post: inside
/// the moments it opens, if it opens any.
fn post(stop_key: &mut StopKey, key: InputKey) -> Instant {
    let mut during = None;
    let posting = || {
        during = Some(Instant::now());
        Ok(())
    };
    let posted = stop_key.posting(&InputEvent::KeyDown(key), posting, &mut |_| {});
    posted.unwrap();
    during.expect("the event was posted")
}

#[test]
fn a_line_that_presses_the_stop_key_does_not_stop_its_own_session() {
    let (mut fake, mut session, number) = on_a_desktop_that_counts_its_keys(&Safety::default());
    // Four presses of Esc, the stop key, in three lines; two would stop.
    let lines = batch("key esc*2\nkey ctrl+esc esc\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((result.done, result.stopped), (3, None));
    // Nor does the look of the next call find it stopped.
    assert!(session.may_act(&mut fake).is_ok());
    assert!(!session.stopped());
}

/// The looks at the window that follow the batch look at the stop key too,
/// inside the moments the line's own presses opened: these sleeps take no
/// time.
#[test]
fn the_looking_after_a_line_that_presses_the_stop_key_does_not_stop_its_session() {
    let (mut fake, mut session, number) = on_a_desktop_that_counts_its_keys(&Safety::default());
    let result = session.run(&mut fake, number, &batch("key esc*2")).unwrap();
    assert_eq!((result.done, result.stopped), (1, None));
    assert_eq!(result.screen, Screen::Unchanged { looks: 3 });
    assert!(session.may_act(&mut fake).is_ok());
    assert!(!session.stopped());
}

/// A drive session whose own moments stay open for an hour, so a press
/// stamped a second from now is inside them, and that moment. `key esc*2`
/// looks at the stop key six times: twice, and once before each event.
fn in_moments_that_stay_open(echo: bool) -> (FakePlatform, Session, u64, Instant) {
    let safety = Safety {
        stop_settle_millis: 3_600_000,
        ..Safety::default()
    };
    let mut fake = fake();
    if echo {
        fake.echo(LAG);
    }
    let mut session = session(Mode::Drive).with_confirmation(&safety);
    let number = session.observe(&mut fake).unwrap().0;
    quiet(&mut fake, 6);
    (
        fake,
        session,
        number,
        Instant::now() + Duration::from_secs(1),
    )
}

#[test]
fn the_persons_presses_during_the_looking_stop_the_session_for_good() {
    let (mut fake, mut session, number, soon) = in_moments_that_stay_open(true);
    // The watch reported both own presses while the line ran. The person
    // presses twice while the batch looks at the window.
    fake.press(&[soon, soon]);
    let result = session.run(&mut fake, number, &batch("key esc*2")).unwrap();
    // The line had run by then.
    assert_eq!((result.done, result.stopped), (1, None));
    let Screen::Unknown { looks: 1, error } = result.screen else {
        panic!("the looking went on: {:?}", result.screen);
    };
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(session.stopped());
    let again = session.run(&mut fake, number, &batch("click #2"));
    assert_eq!(again.unwrap_err().code, ErrorCode::Refused);
    assert_eq!(fake.received(), [ESC_DOWN, ESC_UP, ESC_DOWN, ESC_UP]);
}

/// A watch that is late reports the line's own presses only at a look the
/// looking takes. They are still offhand's, and any more are the person's.
#[test]
fn own_presses_first_reported_during_the_looking_are_left_out_and_no_more() {
    for (persons, stops) in [(0, false), (1, false), (2, true)] {
        let (mut fake, mut session, number, soon) = in_moments_that_stay_open(false);
        fake.press(&vec![soon; 2 + persons]);
        let result = session.run(&mut fake, number, &batch("key esc*2")).unwrap();
        assert_eq!((result.done, result.stopped), (1, None));
        let looked_on = result.screen == Screen::Unchanged { looks: 3 };
        assert_eq!(looked_on, !stops, "{persons}: {:?}", result.screen);
        assert_eq!(session.stopped(), stops, "{persons} of the person's");
    }
}

#[test]
fn the_settle_time_comes_from_the_settings() {
    // One millisecond: this desktop stamps each press later than that.
    let safety = Safety {
        stop_settle_millis: 1,
        ..Safety::default()
    };
    let (mut fake, mut session, number) = on_a_desktop_that_counts_its_keys(&safety);
    let lines = batch("key esc*2\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    // Both presses count as the person's; the second is seen with Esc
    // down, and the guard lets it go.
    is_cut_at(
        &result,
        1,
        "the first 2 of the 2 presses were posted, and then: ",
    );
    assert_eq!(fake.received(), [ESC_DOWN, ESC_UP, ESC_DOWN, ESC_UP]);
    assert!(session.stopped());
}

#[test]
fn a_press_stamped_outside_those_moments_is_the_persons() {
    // Before offhand's first event of the key, and long after its last.
    let before = Instant::now() - Duration::from_secs(1);
    let after = Instant::now() + Duration::from_secs(3600);
    for late in [before, after] {
        let (result, fake) = two_presses_reported_midway(late);
        is_cut_at(
            &result,
            1,
            "the first 1 of the 2 presses were posted, and then: ",
        );
        assert_eq!(fake.received(), [ESC_DOWN, ESC_UP]);
    }
}

#[test]
fn the_persons_presses_among_a_stream_of_own_ones_stop_the_session() {
    // A caller keeps the moments open for good: Esc, a short wait, Esc,
    // and so on. These waits take no time, and an hour of settle time
    // keeps a press stamped a second from now inside the moments.
    let safety = Safety {
        stop_settle_millis: 3_600_000,
        ..Safety::default()
    };
    let (mut fake, mut session, number) = on_a_desktop_that_counts_its_keys(&safety);
    let soon = Instant::now() + Duration::from_secs(1);
    // Three rounds go by, of seven looks each: four for the key line (two,
    // and one before each event) and three for the wait (two, and one
    // after its slice). Then the person presses twice.
    quiet(&mut fake, 3 * 7);
    fake.press(&[soon, soon]);
    let lines = batch(&"key esc\nwait 50\n".repeat(25));
    let result = session.run(&mut fake, number, &lines).unwrap();
    // Three own presses were left out, and no more than those.
    is_stopped_at(&result, 7);
    assert_eq!(fake.received().len(), 3 * 2);
    assert!(session.stopped());
}

#[test]
fn one_press_is_left_out_for_each_own_press_and_no_more() {
    let mut fake = fake();
    let mut stop_key = stop_key(&mut fake, 100);
    let inside = post(&mut stop_key, ESC);
    // The watch reports the own press and one of the person's: one counts.
    fake.press(&[inside, inside]);
    assert!(stop_key.check(&mut fake).is_ok());
    // The person's second press has no own press left to hide behind.
    fake.press(&[inside]);
    assert!(stop_key.check(&mut fake).is_err());
    assert!(stop_key.stopped());
}

#[test]
fn an_own_press_whose_post_failed_hides_no_press() {
    let mut fake = fake();
    let mut stop_key = stop_key(&mut fake, 100);
    let failed = || Err(Error::new(ErrorCode::Io, "the OS said no"));
    let posted = stop_key.posting(&InputEvent::KeyDown(ESC), failed, &mut |_| {});
    assert!(posted.is_err());
    // Both are stamped inside the moments the failed post opened, and
    // both count: a caller whose key lines fail earns nothing to hide
    // the person's presses behind.
    let inside = Instant::now();
    fake.press(&[inside, inside]);
    assert!(stop_key.check(&mut fake).is_err());
    assert!(stop_key.stopped());
}

#[test]
fn an_own_press_the_watch_never_reported_is_no_credit_in_later_moments() {
    let mut fake = fake();
    let mut stop_key = stop_key(&mut fake, 1);
    // Posted, and never reported: one press could still be left out.
    post(&mut stop_key, ESC);
    thread::sleep(Duration::from_millis(3));
    // New moments, with one own press. Of three presses inside them one is
    // left out, not two.
    let inside = post(&mut stop_key, ESC);
    fake.press(&[inside, inside, inside]);
    assert!(stop_key.check(&mut fake).is_err());
    assert!(stop_key.stopped());
}

#[test]
fn another_key_opens_no_such_moments() {
    let mut fake = fake();
    let mut stop_key = stop_key(&mut fake, 100);
    let during = post(&mut stop_key, TAB);
    fake.press(&[during, during]);
    assert!(stop_key.check(&mut fake).is_err());
    assert!(stop_key.stopped());
}

#[test]
fn moments_further_apart_than_the_settle_time_are_not_joined() {
    let mut fake = fake();
    let mut stop_key = stop_key(&mut fake, 1);
    let nap = || thread::sleep(Duration::from_millis(3));
    post(&mut stop_key, ESC);
    nap();
    // Later than the settle time after the first post, and before the
    // second: the person's.
    let between = Instant::now();
    nap();
    post(&mut stop_key, ESC);
    fake.press(&[between, between]);
    assert!(stop_key.check(&mut fake).is_err());
    assert!(stop_key.stopped());
}

#[test]
fn each_own_event_of_the_stop_key_is_followed_by_the_pace_and_no_other_is() {
    let safety = Safety {
        stop_pace_millis: 7,
        ..Safety::default()
    };
    let paused = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&paused);
    let mut fake = fake();
    // It takes no look at the window after a batch, which would sleep too.
    let no_looks = Limits {
        change_looks: 0,
        ..Limits::default()
    };
    let mut session = session_with(Mode::Drive, no_looks)
        .with_confirmation(&safety)
        .with_pause(move |time| log.borrow_mut().push(time));
    let number = session.observe(&mut fake).unwrap().0;

    // Five presses of Esc: ten events of the stop key.
    let result = session.run(&mut fake, number, &batch("key esc*5"));
    assert_eq!(result.unwrap().stopped, None);
    assert_eq!(*paused.borrow(), [Duration::from_millis(7); 10]);

    // Ten events and a click, and Esc goes down and up once among them.
    let lines = batch("key tab ctrl+esc tab*2\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!(result.stopped, None);
    assert_eq!(fake.received().len(), 10 + 10 + 3);
    assert_eq!(paused.borrow().len(), 10 + 2);
}

#[test]
fn the_pace_comes_after_the_post_also_when_the_post_fails() {
    let mut fake = fake();
    let mut stop_key = stop_key(&mut fake, 100);
    let order = RefCell::new(Vec::new());
    let mut post = |key, posted: Result<(), Error>| {
        let posting = || {
            order.borrow_mut().push("post");
            posted
        };
        let mut sleep = |time| {
            assert_eq!(time, Duration::from_millis(30), "the default pace");
            order.borrow_mut().push("sleep");
        };
        let _ = stop_key.posting(&InputEvent::KeyDown(key), posting, &mut sleep);
    };
    post(TAB, Ok(()));
    post(ESC, Ok(()));
    // The key may have gone down all the same.
    post(ESC, Err(Error::new(ErrorCode::Io, "the OS said no")));
    assert_eq!(*order.borrow(), ["post", "post", "sleep", "post", "sleep"]);
}
