//! Tests for `elements`, over a window of this process. An element without
//! a runtime id cannot be made here, so what `joined` would say of one is
//! made up for elements that have one: `element` takes it as it is given.

use std::time::Duration;

use offhand_core::perception::Role;
use windows::Win32::UI::WindowsAndMessaging::{WS_CHILD, WS_POPUP, WS_VISIBLE};
use windows::core::w;

use super::TreeReader;
use super::columns::Rows;
use super::elements::element;
use super::held::{Held, Holdings};
use super::held_tests::{Field, made, made_of, one_reader};
use super::joined::Joined;
use super::look::of_tree;
use crate::com::ComApartment;

#[test]
fn an_element_of_a_joined_region_is_the_answers_element_at_its_place() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    // A window with two fields, and a text of another window, which stands
    // in for what the second answer has at the place of the second field.
    let window = Field(made(w!("made-up"), WS_POPUP | WS_VISIBLE, None));
    let part = || made(w!("part"), WS_CHILD | WS_VISIBLE, Some(window.0));
    let _parts = [part(), part()];
    let text = Field(made_of(
        w!("STATIC"),
        w!("taken-one"),
        WS_POPUP | WS_VISIBLE,
        None,
    ));
    // SAFETY: the reader's objects are live, and the windows are there.
    let (tree, other) = unsafe {
        let of = |window| reader.automation.ElementFromHandle(window);
        let tree = of(window.0).expect("the window is an element");
        let other = of(text.0).expect("the text is an element");
        let tree = tree.BuildUpdatedCache(&reader.tree_request);
        let other = other.BuildUpdatedCache(&reader.joined_request);
        (tree.expect("it is read"), other.expect("it answers"))
    };
    let nothing = || Joined {
        from: None,
        below: Vec::new(),
    };
    let said = Held {
        value: None,
        described: Some("said".to_owned()),
    };
    let second = Joined {
        from: Some((said, other.clone())),
        ..nothing()
    };
    let joined = Joined {
        below: vec![nothing(), second],
        ..nothing()
    };
    let (mut holdings, mut rows, mut live) = (Holdings::new(), Rows::new(), Vec::new());
    let ask = reader.without_id();
    let held = (&mut holdings, Some(&joined), &mut rows, &ask as _);
    let root = element(&tree, held, (7, &[]), &mut live, (false, window.0)).expect("it is listed");
    // The element kept under the handle of the second field is the text,
    // and what is listed of it is read of the text.
    let kept: Vec<bool> = live.iter().map(|kept| kept.element == other).collect();
    assert_eq!(kept, [false, false, true]);
    let listed = |at: usize| {
        let part = &root.children[at];
        (part.handle.0, part.role, part.name.as_str())
    };
    assert_eq!(listed(1), (9, Role::Text, "taken-one"));
    assert_ne!(listed(0).1, Role::Text);
    // What is kept for the look after that read is what was listed.
    let shown = of_tree(&tree, (&holdings, Some(&joined)), &[]);
    let shown = shown
        .expect("it is read")
        .expect("it has no password field");
    let texts = |shown| format!("{shown:?}").contains("role: Text,");
    assert_eq!(
        shown.iter().map(texts).collect::<Vec<_>>(),
        [false, false, true]
    );
    // A window to leave out is left out where the answer's element is it.
    let held = (&mut holdings, Some(&joined), &mut rows, &ask as _);
    let root =
        element(&tree, held, (7, &[text.0]), &mut live, (false, window.0)).expect("it is listed");
    let shown = of_tree(&tree, (&holdings, Some(&joined)), &[text.0]);
    let shown = shown.expect("it is read").map(|shown| shown.len());
    assert_eq!((root.children.len(), shown), (1, Some(2)));
}
