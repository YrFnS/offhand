use offhand_core::platform::MadeBy;

use crate::listed::{Listed, Owner, Seen, Verdict, judge};

const NOTES: Owner = Owner {
    process: 4120,
    started: 133_800_000_000_000_000,
};

/// Another process: it has another id.
const BANK: Owner = Owner {
    process: 9044,
    ..NOTES
};

/// A later process that Windows gave the id of `NOTES` to.
const LATER: Owner = Owner {
    started: NOTES.started + 1,
    ..NOTES
};

#[test]
fn a_handle_names_its_window_while_the_same_process_has_it() {
    assert_eq!(judge(Some(NOTES), Seen::Owned(NOTES)), Verdict::Same);
}

#[test]
fn a_handle_names_nothing_once_its_window_is_gone() {
    assert_eq!(judge(Some(NOTES), Seen::Gone), Verdict::Gone);
}

#[test]
fn a_handle_does_not_follow_its_number_to_another_process() {
    assert_eq!(judge(Some(NOTES), Seen::Owned(BANK)), Verdict::Gone);
}

#[test]
fn a_handle_does_not_follow_its_number_to_a_process_with_the_same_id() {
    assert_eq!(judge(Some(NOTES), Seen::Owned(LATER)), Verdict::Gone);
}

#[test]
fn a_window_whose_process_cannot_be_opened_is_not_taken_for_the_listed_one() {
    assert_eq!(judge(Some(NOTES), Seen::Unopened), Verdict::Unknown);
    assert_eq!(judge(None, Seen::Unopened), Verdict::Unknown);
}

#[test]
fn a_handle_no_listing_gave_out_names_nothing() {
    assert_eq!(judge(None, Seen::Owned(NOTES)), Verdict::Gone);
    assert_eq!(judge(None, Seen::Gone), Verdict::Gone);
    assert_eq!(
        Listed::default().judge(7, Seen::Owned(NOTES)),
        Verdict::Gone
    );
}

/// Every verdict there is, so a new one stops the build here.
#[test]
fn only_the_same_window_passes() {
    for (listed, now) in [
        (Some(NOTES), Seen::Owned(NOTES)),
        (Some(NOTES), Seen::Owned(BANK)),
        (Some(NOTES), Seen::Gone),
        (Some(NOTES), Seen::Unopened),
        (None, Seen::Owned(NOTES)),
    ] {
        let same = matches!(now, Seen::Owned(owner) if listed == Some(owner));
        let passes = match judge(listed, now) {
            Verdict::Same => true,
            Verdict::Gone | Verdict::Unknown => false,
        };
        assert_eq!(passes, same, "{listed:?} {now:?}");
    }
}

#[test]
fn a_new_listing_is_the_truth_for_a_handle_it_holds() {
    let mut listed = Listed::default();
    listed.relist([(7, NOTES)], |_| Seen::Gone);
    assert_eq!(listed.judge(7, Seen::Owned(NOTES)), Verdict::Same);
    assert_eq!(listed.judge(7, Seen::Owned(BANK)), Verdict::Gone);

    // The window closed and its number went to another program's window.
    listed.relist([(7, BANK)], |_| Seen::Owned(BANK));
    assert_eq!(listed.judge(7, Seen::Owned(BANK)), Verdict::Same);
    assert_eq!(listed.judge(7, Seen::Owned(NOTES)), Verdict::Gone);
}

#[test]
fn a_window_a_listing_leaves_out_keeps_its_handle_while_it_is_there() {
    let mut listed = Listed::default();
    listed.relist([(7, NOTES), (8, BANK)], |_| Seen::Gone);
    // 7 is on another virtual desktop; 8 closed.
    let now = |handle| match handle {
        7 => Seen::Owned(NOTES),
        _ => Seen::Gone,
    };
    listed.relist([], now);
    assert_eq!(listed.judge(7, Seen::Owned(NOTES)), Verdict::Same);
    assert_eq!(listed.judge(8, Seen::Owned(BANK)), Verdict::Gone);
    assert_eq!(listed.len(), 1);
}

#[test]
fn a_window_left_out_that_another_process_now_has_is_forgotten() {
    let mut listed = Listed::default();
    listed.relist([(7, NOTES), (8, NOTES)], |_| Seen::Gone);
    // Neither new window is one a listing holds: a tool window, say.
    let now = |handle| match handle {
        7 => Seen::Owned(BANK),
        _ => Seen::Unopened,
    };
    listed.relist([], now);
    assert_eq!(listed.len(), 0);
    assert_eq!(listed.judge(7, Seen::Owned(BANK)), Verdict::Gone);
}

#[test]
fn no_more_is_remembered_than_the_windows_that_are_open() {
    let mut listed = Listed::default();
    // A long-running server: each listing holds one window that the next
    // one finds closed.
    for handle in 0..10_000 {
        listed.relist([(handle, NOTES)], |_| Seen::Gone);
        assert_eq!(listed.len(), 1);
    }
    listed.relist([], |_| Seen::Gone);
    assert_eq!(listed.len(), 0);
}

#[test]
fn core_is_told_the_process_or_that_nobody_knows_it() {
    let process = MadeBy::Process {
        id: NOTES.process,
        started: NOTES.started,
    };
    assert_eq!(MadeBy::from(Seen::Owned(NOTES)), process);
    assert_eq!(MadeBy::from(Seen::Unopened), MadeBy::Unknown);
    assert_eq!(MadeBy::from(Seen::Gone), MadeBy::Gone);
}
