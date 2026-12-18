use crate::elevation::elevated;

/// Nothing here is pure: the one fact comes from Windows. It is asked of
/// offhand's own process only, so it needs no desktop.
#[test]
fn windows_says_whether_this_process_is_elevated() {
    let first = elevated();
    assert!(first.is_some());
    assert_eq!(first, elevated(), "the answer holds for a process's life");
}
