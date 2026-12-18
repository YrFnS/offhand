//! The watch for the person's own input, on the real desktop. Ignored by
//! default; run by hand with
//! `cargo test -p offhand-windows --test person -- --ignored --nocapture`.
//!
//! The person may go on using the machine: the test starts nothing and
//! touches no window. It posts four events that do nothing: the pointer to
//! the pixel it is on, one pixel aside and back, and the release of F24, a
//! key that was not down. It prints counts and a yes or a no, and never
//! which key the person pressed, where their pointer was or when.
//!
//! It fails while the window in front belongs to a program run as
//! administrator and the test is not: Windows then takes the posted events
//! and drops them, and the watch says so.

#![cfg(windows)]

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, NamedKey};
use offhand_core::platform::{InputEvent, InputKey, PersonInput, PersonWatch, Platform};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_XVIRTUALSCREEN,
};

/// How long the test listens with nothing posted.
const LISTEN: Duration = Duration::from_secs(2);

fn look(platform: &mut WindowsPlatform) -> PersonInput {
    let seen = platform.person_input(PersonWatch::Look);
    seen.expect("the watch answers").expect("a watch runs")
}

#[test]
#[ignore = "sets input hooks on the real desktop and posts four events that do nothing"]
fn offhands_own_events_are_not_the_persons() {
    let mut platform =
        WindowsPlatform::new(Duration::from_secs(5)).expect("UI Automation starts on a desktop");
    let none = platform.person_input(PersonWatch::Look);
    assert_eq!(none, Ok(None), "nothing is watched before a start");
    let start = PersonWatch::Start { moves: true };
    let began = platform.person_input(start).expect("the hooks are set");
    assert!(began.is_some(), "Windows can tell");

    let mut point = POINT::default();
    // SAFETY: `point` is a live `POINT`, which the call fills in.
    unsafe { GetCursorPos(&raw mut point) }.expect("Windows says where the pointer is");
    let (x, y) = (point.x, point.y);
    // SAFETY: the calls take an index by value and no pointer.
    let (left, width) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
        )
    };
    let aside = if x + 1 < left + width { x + 1 } else { x - 1 };
    let f24 = InputKey::Key(Key::Named(NamedKey::F(24)));
    let events = [
        (
            "the pointer to where it is",
            InputEvent::PointerMove { x, y },
        ),
        ("one pixel aside", InputEvent::PointerMove { x: aside, y }),
        ("and back", InputEvent::PointerMove { x, y }),
        ("the release of F24", InputEvent::KeyUp(f24)),
    ];

    // With the watch running, `input` is `Ok` only when the hooks saw the
    // event go by as offhand's own, which is never the person's.
    let (mut own, mut beside, mut slowest) = (0, 0, Duration::ZERO);
    for (name, event) in &events {
        let before = look(&mut platform).latest;
        let started = Instant::now();
        let posted = platform.input(event);
        slowest = slowest.max(started.elapsed());
        match posted {
            Ok(()) => own += 1,
            Err(error) => println!("NOT VERIFIED: {name}: {}", error.message),
        }
        beside += usize::from(look(&mut platform).latest != before);
    }
    println!(
        "RAN: {own} of {} events offhand posted were seen as its own; the slowest post took {} \
         microseconds; {beside} looks right after a post showed new input that was not offhand's",
        events.len(),
        slowest.as_micros()
    );

    // A new start forgets what was seen. Nothing is posted from here on.
    let again = platform
        .person_input(start)
        .expect("the hooks are set again");
    assert!(again.is_some());
    sleep(LISTEN);
    let foreign = if look(&mut platform).latest.is_some() {
        "yes"
    } else {
        "no"
    };
    println!(
        "RAN: in {} s with nothing posted, foreign input seen: {foreign}",
        LISTEN.as_secs()
    );

    let ended = platform.person_input(PersonWatch::End);
    assert_eq!(ended, Ok(None), "the watch ends");
    let after = platform.person_input(PersonWatch::Look);
    assert_eq!(after, Ok(None), "and nothing is watched after it");
    assert_eq!(
        own,
        events.len(),
        "every own event is seen as offhand's own"
    );
    // The person may have used the mouse at the very moment of one post.
    assert!(
        beside < events.len(),
        "own events are not reported as theirs"
    );
}
