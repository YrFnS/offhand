use super::choose::may_open;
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
