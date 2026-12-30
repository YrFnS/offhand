use crate::atspi::Node;
use crate::handles::Handles;
use crate::tree::Kept;

fn kept(paths: &[&str]) -> Vec<Kept> {
    let node = |path: &&str| Kept {
        node: Node {
            app: ":1.7".to_owned(),
            path: (*path).to_owned(),
        },
        password: false,
        parent_selects: false,
        pane: None,
        reads_text: false,
        placeless: false,
    };
    paths.iter().map(node).collect()
}

#[test]
fn a_handle_names_the_element_it_was_given_out_for() {
    let mut handles = Handles::default();
    handles.keep(10, 1, kept(&["/frame", "/box"]));
    handles.keep(20, 3, kept(&["/frame", "/entry", "/list"]));
    let path = |handle| {
        handles
            .find(handle)
            .map(|(window, one)| (window, one.node.path.clone()))
    };
    assert_eq!(path(2), Some((10, "/box".to_owned())));
    assert_eq!(path(4), Some((20, "/entry".to_owned())));
    // Never given out: before the first, between none, past the last.
    assert_eq!([path(0), path(6), path(u64::MAX)], [None, None, None]);
}

#[test]
fn a_new_snapshot_of_a_window_ends_the_handles_of_its_earlier_one() {
    let mut handles = Handles::default();
    handles.keep(10, 1, kept(&["/frame", "/box"]));
    handles.keep(20, 3, kept(&["/frame"]));
    handles.keep(10, 4, kept(&["/frame", "/other"]));
    assert!(handles.find(2).is_none());
    assert_eq!(handles.find(5).map(|(window, _)| window), Some(10));
    // The other window's handles live on.
    assert_eq!(handles.find(3).map(|(window, _)| window), Some(20));
}

#[test]
fn the_handles_of_a_window_that_is_not_listed_end() {
    let mut handles = Handles::default();
    handles.keep(10, 1, kept(&["/frame"]));
    handles.keep(20, 2, kept(&["/frame"]));
    handles.retain(|window| window == 20);
    assert!(handles.find(1).is_none() && handles.find(2).is_some());
}
