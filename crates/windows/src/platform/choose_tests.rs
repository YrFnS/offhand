use std::cell::Cell;
use std::time::{Duration, Instant};

use super::choose::{close, may_open};
use crate::person::InputWatch;
use crate::person_thread_tests::alone;

/// That a list opens on the agent's own desktop, and not in background mode
/// on the person's, is seen by the ignored tests in `tests/own_lists.rs`.
#[test]
fn a_list_may_be_opened_in_drive_mode_and_not_in_background_mode() {
    let _alone = alone();
    // The watch of a drive batch, with no hooks set.
    let watch = InputWatch::begin(true, || Ok(())).expect("a watch with no hooks starts");
    assert!(may_open(None, Some(&watch)));
    assert!(!may_open(None, None));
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
