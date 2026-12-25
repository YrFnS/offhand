//! The person's own mouse or keyboard pauses a drive session, and only a
//! resume lifts the pause.

use std::time::Duration;

use super::cut_tests::{BEGUN, DRAG_CUT};
use super::fixtures::{batch, fake, session};
use super::pause::Pause;
use super::stop_key_tests::{is_cut_at, moments, quiet};
use super::{BatchResult, Session};
use crate::actions::{Button, Key, NamedKey};
use crate::config::Drive;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{Answer, InputEvent, InputKey, Modifier, PersonWatch};

const CTRL: InputKey = InputKey::Modifier(Modifier::Ctrl);
const A: InputKey = InputKey::Key(Key::Char('a'));
const TAB: InputKey = InputKey::Key(Key::Named(NamedKey::Tab));
const WATCHED: [PersonWatch; 2] = [PersonWatch::Start { moves: true }, PersonWatch::End];
pub(super) const PAUSED: &str = "input that offhand did not post was seen: the person at the machine used \
                      their own mouse or keyboard, or another program posted input. The session \
                      is paused and runs no line until the person says it may go on";

/// The `[drive]` settings with this grace time.
pub(super) fn grace(millis: u32) -> Drive {
    Drive {
        pause_grace_millis: millis,
        ..Drive::default()
    }
}

/// A session in `mode` with `drive`, which has observed and sleeps through
/// the fake's clock.
pub(super) fn observed(mode: Mode, fake: &mut FakePlatform, drive: &Drive) -> (Session, u64) {
    let mut session = session(mode).with_person(drive).with_pause(fake.sleeper());
    let number = session.observe(fake).unwrap().0;
    (session, number)
}

/// Runs `lines` in drive mode with no grace time. The person takes the
/// mouse when `looks` looks have seen nothing: a line that gets to post
/// takes two, and one more before each event.
fn taken_after(looks: usize, lines: &str) -> (BatchResult, FakePlatform, Session) {
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(0));
    fake.person().acts_after(looks, Duration::ZERO);
    let result = session.run(&mut fake, number, &batch(lines)).unwrap();
    (result, fake, session)
}

pub(super) fn is_paused_at(result: &BatchResult, line: usize) {
    is_paused_midway(result, line, "");
}

/// The same of a line that says `before` first: what it had posted.
pub(super) fn is_paused_midway(result: &BatchResult, line: usize, before: &str) {
    let stop = result.stopped.as_ref().expect("the batch stopped");
    assert_eq!((stop.line, stop.error.code), (line, ErrorCode::Refused));
    assert_eq!(stop.error.message, format!("{before}{PAUSED}"));
    // The line says so, and nothing has to say it again.
    assert_eq!(result.paused.as_deref(), Some(PAUSED));
    assert_eq!(result.pause_untold(), None);
}

fn posted(fake: &FakePlatform) -> Vec<InputEvent> {
    fake.received()
        .iter()
        .map(|received| match received {
            Received::Input(event) => event.clone(),
            Received::Action(..) => panic!("these tests post input only"),
        })
        .collect()
}

#[test]
fn the_persons_input_ends_a_line_at_the_next_event() {
    let (result, mut fake, mut session) = taken_after(2 + 4, "key tab*50\nclick #2\nclick #2");
    assert_eq!((result.done, result.dropped), (0, 2));
    let two = "the first 2 of the 50 presses were posted, and then: ";
    is_paused_midway(&result, 1, two);
    let two_taps = [TAB, TAB].map(|tab| [InputEvent::KeyDown(tab), InputEvent::KeyUp(tab)]);
    assert_eq!(posted(&fake), two_taps.concat(), "4 of 100 events");
    assert!(session.paused());
    assert!(!session.stopped(), "a pause is not a stop");
    // The watch ran for the batch and ended with it.
    assert_eq!(fake.person().asked(), WATCHED);

    // No later batch runs, and none starts a watch.
    let again = session.run(&mut fake, 1, &batch("click #2")).unwrap_err();
    assert_eq!(
        (again.code, again.message.as_str()),
        (ErrorCode::Refused, PAUSED)
    );
    assert_eq!(fake.received().len(), 4);
    assert_eq!(fake.person().asked(), WATCHED);
}

#[test]
fn a_pause_lets_go_of_what_the_line_held_down() {
    // Ctrl and `a` are down when the person takes the keyboard.
    let (result, fake, _) = taken_after(2 + 2, "key ctrl+a*3");
    let one = "the first 1 of the 3 presses were posted, and then: ";
    is_paused_midway(&result, 1, one);
    assert_eq!(
        posted(&fake),
        [
            InputEvent::KeyDown(CTRL),
            InputEvent::KeyDown(A),
            // The guard, newest first.
            InputEvent::KeyUp(A),
            InputEvent::KeyUp(CTRL),
        ]
    );
    // The button is down, and the pointer has not left for the far end.
    let (result, fake, _) = taken_after(2 + 2, "drag #2 #6");
    is_paused_midway(&result, 1, DRAG_CUT);
    let left = Button::Left;
    assert_eq!(
        posted(&fake)[1..],
        [InputEvent::ButtonDown(left), InputEvent::ButtonUp(left)]
    );
}

#[test]
fn input_between_two_lines_pauses_before_the_second_posts() {
    // The first click takes two looks and three events.
    let (result, fake, _) = taken_after(5, "click #2\nclick #3\nclick #2");
    assert_eq!((result.done, result.dropped), (1, 1));
    is_paused_at(&result, 2);
    assert_eq!(fake.received().len(), 3, "the first click and no more");
    assert!(fake.asked().is_empty(), "the risky line asked nobody");
}

/// The session was paused with no line left to refuse: every line that ran
/// is reported as run, the result says that it is paused now, and the next
/// batch is refused.
fn is_paused_after(result: &BatchResult, mut fake: FakePlatform, mut session: Session) {
    assert_eq!(result.pause_untold(), Some(PAUSED));
    assert!(session.paused());
    assert_eq!(fake.person().asked(), WATCHED);
    let received = fake.received().len();
    let again = session.run(&mut fake, 1, &batch("click #2")).unwrap_err();
    assert_eq!(again.message, PAUSED);
    assert_eq!(fake.received().len(), received, "and posts nothing");
}

#[test]
fn input_during_the_last_event_of_a_batch_pauses_the_session() {
    // Two looks and one before each of three events have seen nothing: the
    // person's input comes while the last event is posted.
    let (result, fake, session) = taken_after(2 + 3, "click #2");
    assert_eq!((result.done, &result.stopped), (1, &None), "the line ran");
    assert_eq!(fake.received().len(), 3);
    is_paused_after(&result, fake, session);
}

#[test]
fn input_while_a_drive_line_acts_without_posting_pauses_the_session() {
    // `focus` acts through accessibility in drive mode too, after the
    // line's two looks and with none of its own.
    let (result, fake, session) = taken_after(2, "focus #4");
    assert_eq!((result.done, &result.stopped), (1, &None), "the line ran");
    assert!(matches!(fake.received(), [Received::Action(..)]));
    is_paused_after(&result, fake, session);
}

#[test]
fn input_by_the_time_a_batch_ends_on_an_error_pauses_the_session() {
    // #7 has no place on screen, which the second line learns after its
    // two looks: the batch ends there, on that error and not on a pause.
    let (result, fake, session) = taken_after(2 + 3 + 2, "click #2\nclick #7\nclick #2");
    assert_eq!((result.done, result.dropped), (1, 1));
    let stop = result.stopped.as_ref().expect("the batch stopped");
    assert_eq!(stop.line, 2);
    assert_eq!(stop.error.message, "#7 has no place on screen");
    is_paused_after(&result, fake, session);
}

#[test]
fn input_ends_a_wait() {
    // Two looks, then one after each slice of 50 ms.
    let (result, fake, session) = taken_after(2 + 1, "wait 500\nclick #2");
    is_paused_at(&result, 1);
    assert!(session.paused() && fake.received().is_empty());
    // Two slices, and the time a stop that had begun could still take.
    assert_eq!(fake.slept(), Duration::from_millis(100 + 600 + 50));
}

#[test]
fn a_pause_outlives_a_snapshot_and_a_resume_lifts_it() {
    let (_, mut fake, mut session) = taken_after(2, "click #2");
    assert!(fake.received().is_empty(), "paused before the first event");

    // Observing stays allowed, and a new snapshot lifts nothing.
    let number = session.observe(&mut fake).unwrap().0;
    assert_eq!(number, 2);
    let still = session.run(&mut fake, 2, &batch("click #2")).unwrap_err();
    assert_eq!(still.message, PAUSED);
    assert!(session.paused());

    // The resume listens for the quiet time, posts nothing and lifts it.
    let slept = fake.slept();
    session.resume(&mut fake).unwrap();
    assert_eq!(fake.slept() - slept, Duration::from_millis(1000));
    assert!(!session.paused() && fake.received().is_empty());
    assert_eq!(fake.person().asked(), [WATCHED, WATCHED].concat());
    let result = session.run(&mut fake, 2, &batch("click #2")).unwrap();
    assert_eq!((result.done, result.stopped), (1, None));
}

#[test]
fn a_resume_needs_a_pause_and_a_quiet_person() {
    let refused = |error: Error| {
        assert_eq!(error.code, ErrorCode::Refused);
        error.message
    };
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(0));
    assert_eq!(
        refused(session.resume(&mut fake).unwrap_err()),
        "the session is not paused, so there is no pause to lift"
    );
    assert!(fake.person().asked().is_empty(), "it did not listen");

    fake.person().acts_after(0, Duration::ZERO);
    session.run(&mut fake, number, &batch("click #2")).unwrap();
    // The person is still at it while the resume listens.
    fake.person().acts_after(0, Duration::from_millis(999));
    assert_eq!(
        refused(session.resume(&mut fake).unwrap_err()),
        "the mouse or the keyboard was used in the 1000 ms this listened, so the session stays \
         paused; it goes on when the person says so"
    );
    assert!(session.paused());
    assert_eq!(fake.person().asked(), [WATCHED, WATCHED].concat());
    session.resume(&mut fake).unwrap();
    assert!(!session.paused());
}

#[test]
fn a_resume_with_no_quiet_time_does_not_listen() {
    let drive = Drive {
        pause_quiet_millis: 0,
        ..grace(0)
    };
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &drive);
    fake.person().acts_after(0, Duration::ZERO);
    session.run(&mut fake, number, &batch("click #2")).unwrap();
    let slept = fake.slept();
    session.resume(&mut fake).unwrap();
    assert_eq!(fake.slept(), slept);
    assert_eq!(fake.person().asked(), WATCHED, "the batch's watch only");
}

#[test]
fn input_inside_the_grace_time_does_not_pause() {
    for (at, pauses) in [(299, false), (300, true)] {
        let mut fake = fake();
        let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(300));
        fake.person().acts_after(0, Duration::from_millis(at));
        let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
        assert_eq!(result.stopped.is_some(), pauses, "{at} ms");
        assert_eq!(session.paused(), pauses, "{at} ms");
    }
}

#[test]
fn a_line_the_person_approves_runs_while_their_hand_still_moves() {
    // `click #3` is risky, and the person says yes. Their hand is still on
    // the mouse 299 ms after the answer: the look after the question.
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(300));
    fake.answer(Answer::Yes);
    fake.person().acts_after(1, Duration::from_millis(299));
    let result = session.run(&mut fake, number, &batch("click #3")).unwrap();
    assert_eq!((result.done, result.stopped), (1, None));
    assert_eq!(fake.asked().len(), 1);
}

#[test]
fn the_stop_key_outranks_a_pause() {
    // The watch sees the first press of Esc as input, two events into the
    // line, before the watch on the key has counted two presses.
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(0));
    fake.person().acts_after(2 + 2, Duration::ZERO);
    // The line's two looks at the stop key and one before each event.
    quiet(&mut fake, 2 + 3);
    fake.press(&moments([0, 300]));
    let lines = batch("key ctrl+a*3\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();
    let one = "the first 1 of the 3 presses were posted, and then: ";
    is_cut_at(&result, 1, one);
    assert_eq!(posted(&fake).len(), 4, "two presses and their releases");
    assert!(session.stopped());

    // A resume lifts no stop.
    let error = session.resume(&mut fake).unwrap_err();
    assert!(error.message.contains("stopped the session"), "{error}");
    assert!(session.stopped());
}

#[test]
fn only_a_drive_batch_is_watched() {
    for mode in [Mode::DryRun, Mode::Background] {
        let mut fake = fake();
        let (mut session, number) = observed(mode, &mut fake, &grace(0));
        fake.person().acts_after(0, Duration::ZERO);
        let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
        assert_eq!(result.stopped, None, "{mode:?}");
        assert!(fake.person().asked().is_empty(), "{mode:?}");
        assert!(!session.paused(), "{mode:?}");
    }
    // In drive mode the setting says whether a move counts.
    let still = Drive {
        pause_on_move: false,
        ..Drive::default()
    };
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &still);
    session.run(&mut fake, number, &batch("click #2")).unwrap();
    let asked = [PersonWatch::Start { moves: false }, PersonWatch::End];
    assert_eq!(fake.person().asked(), asked);
}

#[test]
fn a_platform_that_cannot_tell_pauses_for_nobody() {
    let mut fake = fake();
    fake.person().cannot_tell();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(0));
    fake.person().acts_after(0, Duration::ZERO);
    let result = session.run(&mut fake, number, &batch("click #2")).unwrap();
    assert_eq!((result.done, result.stopped), (1, None));
    assert!(!session.paused());
}

#[test]
fn a_watch_that_does_not_start_or_breaks_posts_nothing_more() {
    let broken = || Error::new(ErrorCode::Io, "the watch broke");
    let message = "the person's own mouse and keyboard cannot be watched (io: the watch broke), \
                   and drive mode does not post input that their own could not pause";
    let mut fake = fake();
    let (mut session, number) = observed(Mode::Drive, &mut fake, &grace(0));
    fake.person().fail_after(0, broken());
    let error = session
        .run(&mut fake, number, &batch("click #2"))
        .unwrap_err();
    assert_eq!(
        (error.code, error.message.as_str()),
        (ErrorCode::Refused, message)
    );
    assert!(fake.received().is_empty());

    // The start, the line's two looks and the look before its first event
    // go through; the look before the second fails.
    fake.person().fail_after(4, broken());
    let result = session
        .run(&mut fake, number, &batch("click #2\nclick #2"))
        .unwrap();
    assert_eq!((result.done, result.dropped), (0, 1));
    let error = result.stopped.expect("the batch stopped").error;
    let message = format!("{BEGUN} before a button was pressed, and then: {message}");
    assert_eq!((error.code, error.message), (ErrorCode::Refused, message));
    assert_eq!(posted(&fake), [InputEvent::PointerMove { x: 140, y: 210 }]);
    assert!(!session.paused(), "nobody paused it");
}

#[test]
fn the_watch_ends_when_its_guard_is_dropped() {
    let mut fake = fake();
    let mut watch = Pause::new(Mode::Drive).watch(&mut fake, true).unwrap();
    assert!(watch.platform().windows().is_ok());
    drop(watch);
    assert_eq!(fake.person().asked(), WATCHED);
    // A batch that is not a drive batch starts none, and ends none.
    drop(Pause::new(Mode::Drive).watch(&mut fake, false).unwrap());
    assert_eq!(fake.person().asked(), WATCHED);
}
