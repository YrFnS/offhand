//! The person's stop ends a drive line between two of its events.

use super::cut_tests::{BEGUN, DRAG_CUT};
use super::fixtures::{batch, fake};
use super::stop_key_tests::{is_cut_at, is_stopped_at, moments, quiet, watching};
use super::{BatchResult, Session};
use crate::actions::{Button, Key, NamedKey};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{InputEvent, InputKey, Modifier};

const CTRL: InputKey = InputKey::Modifier(Modifier::Ctrl);
const A: InputKey = InputKey::Key(Key::Char('a'));
const TAB: InputKey = InputKey::Key(Key::Named(NamedKey::Tab));

/// Runs `lines` in drive mode, and the person stops the session when
/// `posted` events of the first line have gone out.
pub(super) fn stop_after(posted: usize, lines: &str) -> (BatchResult, FakePlatform, Session) {
    let mut fake = fake();
    let (mut session, number) = watching(Mode::Drive, &mut fake);
    // The line's two looks, then one before each event.
    quiet(&mut fake, 2 + posted);
    fake.press(&moments([0, 300]));
    let result = session.run(&mut fake, number, &batch(lines)).unwrap();
    (result, fake, session)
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
fn a_stop_ends_a_repeated_key_at_the_next_event() {
    let lines = "key tab*50\nclick #2\nclick #2";
    let (result, mut fake, mut session) = stop_after(4, lines);
    // This line is reported, with what it had posted, and the rest dropped.
    assert_eq!((result.done, result.dropped), (0, 2));
    is_cut_at(
        &result,
        1,
        "the first 2 of the 50 presses were posted, and then: ",
    );
    let two_taps = [TAB, TAB].map(|tab| [InputEvent::KeyDown(tab), InputEvent::KeyUp(tab)]);
    assert_eq!(posted(&fake), two_taps.concat(), "4 of 100 events");

    // The stop is for good, as one seen before a line is.
    assert!(session.stopped());
    let again = session.run(&mut fake, 1, &batch("click #2")).unwrap_err();
    assert_eq!(again.code, ErrorCode::Refused);
    assert_eq!(fake.received().len(), 4);
}

#[test]
fn a_stop_between_a_press_and_its_release_lets_everything_go() {
    // Ctrl and `a` are down when the person stops the session.
    let (result, fake, _) = stop_after(2, "key ctrl+a*3");
    is_cut_at(
        &result,
        1,
        "the first 1 of the 3 presses were posted, and then: ",
    );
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
    let (result, fake, _) = stop_after(2, "drag #2 #6");
    is_cut_at(&result, 1, DRAG_CUT);
    assert_eq!(
        posted(&fake),
        [
            InputEvent::PointerMove { x: 140, y: 210 },
            InputEvent::ButtonDown(Button::Left),
            InputEvent::ButtonUp(Button::Left),
        ]
    );
}

#[test]
fn a_stop_ends_a_type_line_at_the_next_character() {
    let (result, fake, session) = stop_after(2, r#"type "hello""#);
    is_cut_at(
        &result,
        1,
        "the first 2 of the 5 characters were posted, and then: ",
    );
    let typed = ["h", "e"].map(|typed| InputEvent::Text(typed.to_owned()));
    assert_eq!(posted(&fake), typed);
    assert!(session.stopped());
}

#[test]
fn a_stop_while_the_window_is_read_posts_nothing() {
    // Seen at the look before the first event, after the line's own two.
    let (result, fake, session) = stop_after(0, "key tab*50");
    is_stopped_at(&result, 1);
    assert!(fake.received().is_empty());
    assert!(session.stopped());
}

#[test]
fn a_watch_that_breaks_midway_ends_the_line_and_lets_everything_go() {
    let mut fake = fake();
    let (mut session, number) = watching(Mode::Drive, &mut fake);
    // Through: two looks, the read of the focused element between them,
    // the list of windows, the look before Ctrl goes down, and Ctrl. The
    // look before `a` fails.
    fake.fail_after(6, Error::new(ErrorCode::Io, "the watch broke"));
    let lines = batch("key ctrl+a\nclick #2");
    let result = session.run(&mut fake, number, &lines).unwrap();

    assert_eq!((result.done, result.dropped), (0, 1));
    let error = result.stopped.expect("the batch stopped").error;
    assert_eq!(error.code, ErrorCode::Refused);
    let said = format!(
        "{BEGUN} before its first key was pressed, and then: the stop key cannot be watched \
         (io: the watch broke)"
    );
    assert!(error.message.starts_with(&said), "{}", error.message);
    assert_eq!(
        posted(&fake),
        [InputEvent::KeyDown(CTRL), InputEvent::KeyUp(CTRL)]
    );
    assert!(!session.stopped(), "nobody stopped it");
}
