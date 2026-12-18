//! A press of the stop key that offhand posts itself is not the person's.

use std::thread;
use std::time::{Duration, Instant};

use super::fixtures::{batch, fake, session};
use super::stop_key::StopKey;
use super::stop_key_tests::{is_stopped_at, quiet, watching};
use super::{BatchResult, Session};
use crate::actions::{Key, NamedKey};
use crate::config::Safety;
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

/// A stop key with this settle time, whose watch has started. An hour is
/// one that no slow test machine outlasts.
fn stop_key(fake: &mut FakePlatform, stop_settle_millis: u32) -> StopKey {
    let safety = Safety {
        stop_settle_millis,
        ..Safety::default()
    };
    let mut stop_key = StopKey::from_settings(&safety);
    stop_key.check(fake).unwrap();
    stop_key
}

fn post(stop_key: &mut StopKey, key: InputKey) {
    stop_key
        .posting(&InputEvent::KeyDown(key), || Ok(()))
        .unwrap();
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
    is_stopped_at(&result, 1);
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
        is_stopped_at(&result, 1);
        assert_eq!(fake.received(), [ESC_DOWN, ESC_UP]);
    }
}

#[test]
fn a_press_the_person_makes_inside_those_moments_is_not_seen() {
    // The shortcut `StopKey::posting` states.
    let mut fake = fake();
    let mut stop_key = stop_key(&mut fake, 3_600_000);
    post(&mut stop_key, ESC);
    let now = Instant::now();
    fake.press(&[now, now]);
    assert!(stop_key.check(&mut fake).is_ok());
    assert!(!stop_key.stopped());
}

#[test]
fn another_key_opens_no_such_moments() {
    let mut fake = fake();
    let mut stop_key = stop_key(&mut fake, 3_600_000);
    post(&mut stop_key, TAB);
    let now = Instant::now();
    fake.press(&[now, now]);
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
