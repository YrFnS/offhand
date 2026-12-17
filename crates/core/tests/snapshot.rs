//! How a platform's raw tree becomes a numbered snapshot.

use offhand_core::perception::{Role, Snapshot};
use offhand_core::platform::{ElementHandle, RawElement};

fn node(handle: u64, role: Role, name: &str, children: Vec<RawElement>) -> RawElement {
    let mut node = RawElement::new(ElementHandle(handle), role, name);
    node.children = children;
    node
}

/// Handles are chosen to differ from the ids core assigns.
fn tree() -> RawElement {
    node(
        50,
        Role::Window,
        "Editor",
        vec![
            node(
                40,
                Role::Menu,
                "File",
                vec![
                    node(30, Role::MenuItem, "Open", vec![]),
                    node(20, Role::MenuItem, "Save", vec![]),
                ],
            ),
            node(10, Role::Button, "Run", vec![]),
        ],
    )
}

#[test]
fn elements_are_numbered_from_one_in_tree_order() {
    let snapshot = Snapshot::from_tree(tree());
    let listed: Vec<(u32, u32, &str)> = snapshot
        .elements()
        .iter()
        .map(|element| (element.id, element.depth, element.name.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            (1, 0, "Editor"),
            (2, 1, "File"),
            (3, 2, "Open"),
            (4, 2, "Save"),
            (5, 1, "Run"),
        ]
    );
}

#[test]
fn an_id_leads_to_its_element_and_its_handle() {
    let snapshot = Snapshot::from_tree(tree());
    assert_eq!(snapshot.element(4).unwrap().name, "Save");
    assert_eq!(snapshot.handle(4), Some(ElementHandle(20)));
    assert_eq!(snapshot.handle(1), Some(ElementHandle(50)));
    for unknown in [0, 6, u32::MAX] {
        assert!(snapshot.element(unknown).is_none());
        assert!(snapshot.handle(unknown).is_none());
    }
}

#[test]
fn a_password_field_never_has_a_value() {
    let mut password = RawElement::new(ElementHandle(2), Role::TextField, "Password");
    password.state.password = true;
    password.value = Some("hunter2".to_owned());
    let mut user = RawElement::new(ElementHandle(3), Role::TextField, "User");
    user.value = Some("sam".to_owned());

    let snapshot = Snapshot::from_tree(node(1, Role::Dialog, "Sign in", vec![password, user]));

    let password = snapshot.element(2).unwrap();
    assert!(password.state.password);
    assert_eq!(password.value, None);
    assert_eq!(snapshot.element(3).unwrap().value.as_deref(), Some("sam"));
}
