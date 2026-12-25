use offhand_core::platform::MadeBy;

use crate::listed::{Owner, Seen, Verdict, judge};

const LISTED: Owner = Owner {
    process: 4242,
    started: 8_675_309,
};

#[test]
fn the_window_of_the_process_that_was_listed_is_the_same() {
    assert_eq!(judge(Some(LISTED), Seen::Owned(LISTED)), Verdict::Same);
}

#[test]
fn a_window_of_another_process_is_not() {
    let other = Owner {
        process: 4243,
        ..LISTED
    };
    assert_eq!(judge(Some(LISTED), Seen::Owned(other)), Verdict::Gone);
}

#[test]
fn a_later_process_with_the_same_id_is_another_process() {
    let later = Owner {
        started: LISTED.started + 1,
        ..LISTED
    };
    assert_eq!(judge(Some(LISTED), Seen::Owned(later)), Verdict::Gone);
}

#[test]
fn an_id_no_listing_gave_out_names_nothing() {
    assert_eq!(judge(None, Seen::Owned(LISTED)), Verdict::Gone);
    assert_eq!(judge(None, Seen::Gone), Verdict::Gone);
}

#[test]
fn a_closed_window_is_gone() {
    assert_eq!(judge(Some(LISTED), Seen::Gone), Verdict::Gone);
}

#[test]
fn a_window_of_no_known_process_is_never_taken_for_the_one_listed() {
    assert_eq!(judge(Some(LISTED), Seen::Unknown), Verdict::Unknown);
    assert_eq!(judge(None, Seen::Unknown), Verdict::Unknown);
}

#[test]
fn core_is_told_the_process_or_that_nobody_knows_it() {
    let process = MadeBy::Process {
        id: LISTED.process,
        started: LISTED.started,
    };
    assert_eq!(MadeBy::from(Seen::Owned(LISTED)), process);
    assert_eq!(MadeBy::from(Seen::Unknown), MadeBy::Unknown);
    assert_eq!(MadeBy::from(Seen::Gone), MadeBy::Gone);
}
