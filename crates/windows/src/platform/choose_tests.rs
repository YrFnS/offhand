use std::cell::Cell;
use std::time::{Duration, Instant};

use super::choose::{close, looked_for, may_open, within};

/// That a list opens on the agent's own desktop, and not in background mode
/// on the person's, is seen by the ignored tests in `tests/own_lists.rs`.
#[test]
fn a_list_may_be_opened_in_drive_mode_and_not_in_background_mode() {
    assert!(may_open(None, true));
    assert!(!may_open(None, false));
}

#[test]
fn a_list_reads_as_closed_when_the_choice_is_done() {
    // Edge shows it a moment after the list was told to close.
    let told = Cell::new(None);
    let closed = || {
        told.get()
            .is_some_and(|at: Instant| at.elapsed().as_millis() >= 90)
    };
    close(closed, Duration::ZERO, || told.set(Some(Instant::now())));
    assert!(closed());
}

#[test]
fn a_list_is_told_to_close_only_when_it_does_not_by_itself_and_not_waited_for_without_end() {
    let told = Cell::new(0);
    close(|| true, Duration::ZERO, || told.set(told.get() + 1));
    assert_eq!(told.get(), 0);
    close(|| false, Duration::ZERO, || told.set(told.get() + 1));
    assert_eq!(told.get(), 1);
}

#[test]
fn what_an_app_does_with_a_click_is_waited_for_and_not_without_end() {
    let looks = Cell::new(0);
    let third = || {
        looks.set(looks.get() + 1);
        looks.get() == 3
    };
    assert!(within(Duration::from_secs(5), third));
    assert_eq!(looks.get(), 3);
    assert!(!within(Duration::from_millis(1), || false));
}

#[test]
fn an_option_that_comes_after_the_first_ones_is_waited_for_and_not_without_end() {
    let looks = Cell::new(0);
    let look = |answers: &'static [Result<(bool, Option<&'static str>), &'static str>]| {
        looks.set(0);
        let next = || {
            let at = looks.replace(looks.get() + 1);
            answers[at.min(answers.len() - 1)]
        };
        looked_for(next, Duration::from_millis(60), Duration::from_millis(250))
    };
    // Not open, being drawn, open with others, and with the one named.
    let late = look(&[
        Ok((false, None)),
        Err("drawn"),
        Ok((true, None)),
        Ok((true, Some("Pears"))),
    ]);
    assert_eq!((late, looks.get()), (Ok((true, Some("Pears"))), 4));
    // One that has no such option says so, and one that shows none.
    let began = Instant::now();
    assert_eq!(look(&[Ok((true, None))]), Ok((true, None)));
    assert!(began.elapsed() < Duration::from_secs(5));
    assert!(looks.get() > 1);
    assert_eq!(look(&[Ok((false, None))]), Ok((false, None)));
    assert_eq!(look(&[Err("gone")]), Err("gone"));
}
