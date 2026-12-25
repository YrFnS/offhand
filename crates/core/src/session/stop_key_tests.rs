//! The person at the machine stops a session with the stop key, for good.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::fixtures::{batch, fake, handle, session, session_with, stop_code};
use super::stop_key::is_stop;
use super::{BatchResult, Session};
use crate::actions::{Button, Key, NamedKey};
use crate::config::{Limits, Safety};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, ElementAction, InputEvent, InputKey, Modifier};

const ACTING: [Mode; 3] = [Mode::Background, Mode::Auto, Mode::Drive];
pub(super) const STOPPED: &str = "the person at the machine stopped the session with the stop key (esc); \
                       it runs nothing more";

/// Moments `millis` after one start, oldest first.
pub(super) fn moments<const N: usize>(millis: [u64; N]) -> [Instant; N] {
    let start = Instant::now();
    millis.map(|millis| start + Duration::from_millis(millis))
}

pub(super) fn is_stopped_at(result: &BatchResult, line: usize) {
    is_cut_at(result, line, "");
}

/// The same of a line that says `before` first: what it had posted.
pub(super) fn is_cut_at(result: &BatchResult, line: usize, before: &str) {
    let stop = result.stopped.as_ref().expect("the batch stopped");
    assert_eq!((stop.line, stop.error.code), (line, ErrorCode::Refused));
    assert_eq!(stop.error.message, format!("{before}{STOPPED}"));
}

/// Scripts `looks` looks at the stop key that see no press. A line that
/// gets as far as acting takes two: one before it, one when it has passed
/// its checks. A drive line takes one more before each event it posts.
pub(super) fn quiet(fake: &mut FakePlatform, looks: usize) {
    for _ in 0..looks {
        fake.press(&[]);
    }
}

/// A session that has observed, so its watch on the stop key has started
/// and the next look reports what a test scripts.
pub(super) fn watching(mode: Mode, fake: &mut FakePlatform) -> (Session, u64) {
    let mut session = session(mode);
    let number = session.observe(fake).unwrap().0;
    (session, number)
}

#[test]
fn the_presses_must_be_enough_and_close_enough() {
    let limit = Duration::from_millis(600);
    let stops = |millis: &[u64], count| {
        let start = Instant::now();
        let presses: Vec<Instant> = millis
            .iter()
            .map(|millis| start + Duration::from_millis(*millis))
            .collect();
        is_stop(&presses, count, limit)
    };
    assert!(!stops(&[], 2), "no press");
    assert!(!stops(&[0], 2), "too few");
    assert!(!stops(&[0, 601], 2), "enough, too far apart");
    assert!(stops(&[0, 600], 2), "exactly at the limit");
    assert!(stops(&[0, 100, 200], 2), "more than enough");
    assert!(stops(&[0, 700, 900], 2), "the last two are close enough");
    assert!(!stops(&[0, 700, 1400], 2), "many, each too late");
    assert!(
        stops(&[0, 300, 600], 3),
        "the first to the last, not each gap"
    );
    assert!(!stops(&[0, 300, 601], 3));
    assert!(stops(&[0], 1), "one press is enough when one is asked for");
    assert!(!stops(&[], 1));
}

#[test]
fn a_stop_before_the_first_line_runs_nothing() {
    for mode in ACTING {
        let mut fake = fake();
        let (mut session, number) = watching(mode, &mut fake);
        // Pressed while no call was in progress.
        fake.press(&moments([0, 300]));
        let result = session
            .run(&mut fake, number, &batch("click #2\nclick #2"))
            .unwrap();
        assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}");
        is_stopped_at(&result, 1);
        assert!(fake.received().is_empty(), "{mode:?}");
        assert!(session.stopped());
    }
}

#[test]
fn a_stop_between_two_lines_drops_the_second() {
    let mut fake = fake();
    let (mut session, number) = watching(Mode::Background, &mut fake);
    quiet(&mut fake, 2);
    fake.press(&moments([0, 300]));
    let lines = batch("click #2\nclick #2\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((result.done, result.dropped), (1, 1));
    is_stopped_at(&result, 2);
    let press = Received::Action(handle(2), ElementAction::Press);
    assert_eq!(fake.received(), [press]);
}

#[test]
fn presses_seen_at_different_looks_add_up() {
    let mut fake = fake();
    let (mut session, number) = watching(Mode::Background, &mut fake);
    let [first, late, soon] = moments([0, 601, 700]);
    // Before the first line; too long after, when that line is about to
    // act; soon enough after the second press, before the second line.
    for press in [first, late, soon] {
        fake.press(&[press]);
    }
    let lines = batch("click #2\nclick #2\nclick #2\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((result.done, result.dropped), (1, 2));
    is_stopped_at(&result, 2);
}

#[test]
fn a_stop_while_the_question_is_open_outranks_the_yes() {
    for mode in ACTING {
        let mut fake = fake();
        let (mut session, number) = watching(mode, &mut fake);
        // Nothing before the line. The gate stops `click #3`, "Send"; the
        // person stops the session while its question is open, and the
        // question still gets a yes.
        quiet(&mut fake, 1);
        fake.press(&moments([0, 300]));
        fake.answer(Answer::Yes);
        let lines = batch("click #3\nclick #2");
        let result = session.run(&mut fake, number, &lines).unwrap();
        assert_eq!(fake.asked().len(), 1, "{mode:?}: the question was shown");
        assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}");
        is_stopped_at(&result, 1);
        assert!(fake.received().is_empty(), "{mode:?}");

        let refused = Error::new(ErrorCode::Refused, STOPPED);
        assert!(session.stopped());
        assert_eq!(session.run(&mut fake, number, &lines), Err(refused.clone()));
        assert_eq!(session.observe(&mut fake).unwrap_err(), refused);
        assert!(fake.received().is_empty(), "{mode:?}");
    }
}

#[test]
fn a_stop_in_drive_mode_leaves_nothing_held_down() {
    let mut fake = fake();
    let (mut session, number) = watching(Mode::Drive, &mut fake);
    // The first line: its two looks, and one before each of its five
    // events.
    quiet(&mut fake, 2 + 5);
    fake.press(&moments([0, 1]));
    let lines = batch("click #2 ctrl\nclick #2 ctrl");
    let result = session.run(&mut fake, number, &lines).unwrap();
    is_stopped_at(&result, 2);
    // The first line, whole: what it pressed, it released. Nothing after.
    let ctrl = InputKey::Modifier(Modifier::Ctrl);
    let posted = [
        InputEvent::PointerMove { x: 140, y: 210 },
        InputEvent::KeyDown(ctrl),
        InputEvent::ButtonDown(Button::Left),
        InputEvent::ButtonUp(Button::Left),
        InputEvent::KeyUp(ctrl),
    ];
    assert_eq!(fake.received(), posted.map(Received::Input));
}

#[test]
fn a_stop_during_a_wait_ends_the_wait() {
    for mode in ACTING {
        let paused = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&paused);
        let mut session = session_with(mode, Limits::default())
            .with_pause(move |time| log.borrow_mut().push(time));
        let mut fake = fake();
        let number = session.observe(&mut fake).unwrap().0;
        // Nothing before the line, as it starts or after its first slice.
        quiet(&mut fake, 3);
        fake.press(&moments([0, 300]));
        let result = session
            .run(&mut fake, number, &batch("wait 1000\nclick #2"))
            .unwrap();
        assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}");
        is_stopped_at(&result, 1);
        assert_eq!(*paused.borrow(), [50, 50].map(Duration::from_millis));
        assert!(fake.received().is_empty(), "{mode:?}");
    }
}

#[test]
fn a_stopped_session_stays_stopped() {
    let mut fake = fake();
    let (mut session, number) = watching(Mode::Background, &mut fake);
    fake.press(&moments([0, 300]));
    let lines = batch("click #2");
    is_stopped_at(&session.run(&mut fake, number, &lines).unwrap(), 1);

    let refused = Error::new(ErrorCode::Refused, STOPPED);
    for _ in 0..2 {
        // The platform is not even asked: its next call would fail.
        fake.fail_next(Error::new(ErrorCode::Io, "the OS said no"));
        assert_eq!(session.run(&mut fake, number, &lines), Err(refused.clone()));
        assert_eq!(session.observe(&mut fake).unwrap_err(), refused);
        // Also when the batch is wrong in another way.
        assert_eq!(session.run(&mut fake, 99, &lines), Err(refused.clone()));
    }
    assert!(session.stopped());
    assert!(fake.received().is_empty());
}

#[test]
fn a_session_whose_stop_key_cannot_be_watched_runs_nothing() {
    let message = "the stop key cannot be watched (unsupported: this OS watches no key), and a \
                   session that the person at the machine cannot stop does not act";
    for mode in ACTING {
        let mut fake = fake();
        let (mut session, _) = watching(mode, &mut fake);
        let cannot = Error::new(ErrorCode::Unsupported, "this OS watches no key");
        // Reading acts on nothing, so a session nobody can stop may read.
        fake.fail_next(cannot.clone());
        let number = session.observe(&mut fake).unwrap().0;

        // A watch that stays broken fails every look, so no batch runs.
        for _ in 0..3 {
            fake.fail_next(cannot.clone());
            let lines = batch("click #2\nwait 5");
            let result = session.run(&mut fake, number, &lines).unwrap();
            assert_eq!((result.done, result.dropped), (0, 1), "{mode:?}");
            assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
            assert_eq!(result.stopped.unwrap().error.message, message);
        }
        // Also when the look that fails is the one just before the act:
        // auto mode has read the element once more, to choose the way.
        fake.fail_after(2 + usize::from(mode == Mode::Auto), cannot);
        let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
        assert_eq!(result.stopped.unwrap().error.message, message);
        assert!(fake.received().is_empty(), "{mode:?}");
        assert!(!session.stopped(), "nobody stopped it");
    }
}

#[test]
fn a_stop_key_setting_that_names_no_key_runs_nothing() {
    let safety = Safety {
        stop_key: "ctrl+esc".to_owned(),
        ..Safety::default()
    };
    let mut fake = fake();
    let mut session = session(Mode::Background).with_confirmation(&safety);
    let number = session.observe(&mut fake).unwrap().0;
    let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
    let error = result.stopped.unwrap().error;
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(
        error.message.starts_with(
            "the stop key cannot be watched (invalid_config: safety.stop_key `ctrl+esc` must be"
        ),
        "{}",
        error.message
    );
    assert!(fake.received().is_empty());
    assert!(fake.watched().is_empty());
}

#[test]
fn the_configured_key_and_count_are_the_ones_watched() {
    let safety = Safety {
        stop_key: "f9".to_owned(),
        stop_presses: 1,
        ..Safety::default()
    };
    let mut fake = fake();
    let mut session = session(Mode::Background).with_confirmation(&safety);
    let number = session.observe(&mut fake).unwrap().0;
    assert_eq!(fake.watched(), [Key::Named(NamedKey::F(9))]);
    fake.press(&moments([0]));
    let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!(stop_code(&result), Some(ErrorCode::Refused));
    assert!(session.stopped());
    assert!(fake.received().is_empty());
}

#[test]
fn an_acting_session_watches_from_its_first_call_and_a_dry_run_never() {
    for mode in ACTING {
        let mut fake = fake();
        session(mode).observe(&mut fake).unwrap();
        assert_eq!(fake.watched(), [Key::Named(NamedKey::Escape)], "{mode:?}");
        let mut fake = super::fixtures::fake();
        let waited = session(mode).run(&mut fake, 0, &batch("wait 1")).unwrap();
        assert_eq!(waited.done, 1);
        assert_eq!(fake.watched(), [Key::Named(NamedKey::Escape)], "{mode:?}");
    }

    let mut fake = fake();
    let mut session = session(Mode::DryRun);
    let number = session.observe(&mut fake).unwrap().0;
    fake.press(&moments([0, 1]));
    let lines = batch("click #2\nwait 300\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((result.done, result.stopped), (3, None));
    assert!(fake.watched().is_empty(), "a dry run watches nothing");
    assert!(!session.stopped());
}
