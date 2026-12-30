//! The turn a question waits for. No window is made, and each test has a
//! name of its own for the turn, so none waits for a real question.

use std::thread::spawn;
use std::time::{Duration, Instant};

use offhand_core::platform::Answer;
use windows::Win32::UI::WindowsAndMessaging::{PEEK_MESSAGE_REMOVE_TYPE, PostQuitMessage, WM_QUIT};
use windows::core::{HSTRING, PCWSTR};

use super::next;
use super::turn::{Turn, taken};

fn name(of: &str) -> HSTRING {
    HSTRING::from(format!("Local\\offhand test {of} {}", std::process::id()))
}

/// Tries for the turn `name` from a thread of its own, for `wait`.
fn tries(name: &HSTRING, wait: Duration) -> (Option<Answer>, Duration) {
    let name = name.clone();
    let trying = spawn(move || {
        let started = Instant::now();
        let turn = Turn::take(PCWSTR(name.as_ptr()), started + wait).expect("Windows has turns");
        (turn.err(), started.elapsed())
    });
    trying.join().expect("the thread ends")
}

#[test]
fn a_second_question_waits_for_the_first_and_no_longer_than_its_own_time() {
    let name = name("one at a time");
    let wait = Duration::from_millis(200);
    let first = Turn::take(PCWSTR(name.as_ptr()), Instant::now() + wait);
    let first = first.expect("Windows has turns").expect("nobody has it");

    let (unasked, waited) = tries(&name, wait);
    assert_eq!(unasked, Some(Answer::TimedOut), "its turn never came");
    assert!(waited >= wait, "it waited its own time out: {waited:?}");
    assert!(waited < wait + Duration::from_secs(2), "{waited:?}");

    drop(first);
    let (unasked, waited) = tries(&name, Duration::from_secs(5));
    assert_eq!(unasked, None, "the turn is free once the first is gone");
    assert!(waited < Duration::from_secs(2), "{waited:?}");
}

#[test]
fn the_turn_of_a_thread_that_ended_without_giving_it_back_is_free() {
    let name = name("left behind");
    let held = name.clone();
    let holder = spawn(move || {
        let turn = Turn::take(
            PCWSTR(held.as_ptr()),
            Instant::now() + Duration::from_secs(5),
        );
        // Never given back: the thread ends with it.
        std::mem::forget(turn.expect("Windows has turns").expect("nobody has it"));
    });
    holder.join().expect("the thread ends");
    let (unasked, _) = tries(&name, Duration::from_secs(5));
    assert_eq!(unasked, None);
}

#[test]
fn a_thread_that_is_asked_to_end_while_it_waits_asks_nothing_and_still_ends() {
    let name = name("asked to end");
    let deadline = Instant::now() + Duration::from_secs(5);
    let first = Turn::take(PCWSTR(name.as_ptr()), deadline);
    let _first = first.expect("Windows has turns").expect("nobody has it");
    let held = name.clone();
    let waiting = spawn(move || {
        // SAFETY: the call takes a number and no pointer.
        unsafe { PostQuitMessage(7) };
        let turn = Turn::take(PCWSTR(held.as_ptr()), deadline).expect("Windows has turns");
        let again = next(PEEK_MESSAGE_REMOVE_TYPE(0)).expect("the request is put back");
        (turn.err(), again.message, again.wParam.0)
    });
    let (unasked, message, code) = waiting.join().expect("the thread ends");
    assert_eq!(unasked, Some(Answer::No));
    assert_eq!(
        (message, code),
        (WM_QUIT, 7),
        "for the loop around the question"
    );
}

#[test]
fn a_look_sees_a_turn_that_is_held_and_takes_nothing_itself() {
    let name = name("looked at");
    let at = PCWSTR(name.as_ptr());
    assert!(!taken(at), "nobody has it");
    // Two that look at once, as two drawings do, never see each other.
    let looks = || {
        let other = name.clone();
        spawn(move || {
            (0..20_000)
                .filter(|_| taken(PCWSTR(other.as_ptr())))
                .count()
        })
    };
    for looking in [looks(), looks()] {
        assert_eq!(looking.join().expect("the thread ends"), 0, "a look");
    }
    let first = Turn::take(at, Instant::now() + Duration::from_secs(5));
    let first = first.expect("Windows has turns");
    let first = first.expect("the looks left it free");
    assert!(taken(at), "it is held, as its own thread sees");
    let other = name.clone();
    let looked = spawn(move || taken(PCWSTR(other.as_ptr())));
    assert!(looked.join().expect("the thread ends"), "and another");
    drop(first);
    assert!(!taken(at), "and free once it is given back");
}
