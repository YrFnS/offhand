//! When the answer for a point is relied on, with answers of the test's
//! own. What Edge answers is in `tests/own_mouse_page.rs`.

use std::thread::sleep;
use std::time::{Duration, Instant};

use super::point::settled;

/// What `settled` makes of an app that says `guess` for `stale` after the
/// first ask, then `right`, and takes `slow` for each answer.
fn after(stale: u64, slow: u64) -> Option<&'static str> {
    let started = Instant::now();
    let ask = || {
        let early = started.elapsed() < Duration::from_millis(stale);
        sleep(Duration::from_millis(slow));
        Ok(Some(if early { "guess" } else { "right" }))
    };
    settled("guess", ask, |one, other| Ok(one == other)).expect("nothing fails")
}

#[test]
fn a_first_answer_that_is_a_guess_is_not_the_one_relied_on() {
    assert_eq!(after(10, 0), Some("right"));
    assert_eq!(after(150, 0), Some("right"));
    // An answer is as old as its question: one long wait shows nothing.
    assert_eq!(after(150, 220), Some("right"));
}

#[test]
fn an_answer_that_keeps_changing_or_goes_away_is_none() {
    let mut count = 0;
    let ask = || {
        count += 1;
        Ok(Some(count))
    };
    let changing = settled(0, ask, |one, other| Ok(one == other));
    assert_eq!(changing.expect("nothing fails"), None);
    assert_eq!(settled(0, || Ok(None), |_, _| Ok(true)).unwrap(), None);
}
