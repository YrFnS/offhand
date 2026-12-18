use crate::handles::Handles;

#[test]
fn a_handle_names_its_window_and_element() {
    let mut handles = Handles::new();
    handles.keep('a', 1, vec!["root", "button"]);
    handles.keep('b', 3, vec!["other"]);
    assert_eq!(handles.find(1), Some(('a', &"root")));
    assert_eq!(handles.find(2), Some(('a', &"button")));
    assert_eq!(handles.find(3), Some(('b', &"other")));
}

#[test]
fn a_handle_never_given_out_names_nothing() {
    let mut handles = Handles::new();
    assert_eq!(handles.find(1), None);
    handles.keep('a', 5, vec!["root"]);
    assert_eq!(handles.find(0), None);
    assert_eq!(handles.find(4), None);
    assert_eq!(handles.find(6), None);
    assert_eq!(handles.find(u64::MAX), None);
}

#[test]
fn a_new_snapshot_ends_only_its_own_windows_earlier_handles() {
    let mut handles = Handles::new();
    handles.keep('a', 1, vec!["old root", "old button"]);
    handles.keep('b', 3, vec!["other"]);
    handles.forget(|window| window == 'a');
    handles.keep('a', 4, vec!["new root"]);
    assert_eq!(handles.find(1), None);
    assert_eq!(handles.find(2), None);
    assert_eq!(handles.find(3), Some(('b', &"other")));
    assert_eq!(handles.find(4), Some(('a', &"new root")));
}
