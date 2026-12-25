//! How a platform's raw tree becomes a numbered snapshot.

use offhand_core::perception::{Role, Snapshot};
use offhand_core::platform::{ElementHandle, RawElement};

#[test]
fn a_card_field_shows_no_value_but_that_it_is_empty() {
    let field = |handle, name: &str, value: &str| {
        let mut field = RawElement::new(ElementHandle(handle), Role::TextField, name);
        field.value = Some(value.to_owned());
        field
    };
    let mut number = field(2, "Card number", "4111 1111 1111 1111");
    number.children = vec![node(3, Role::Text, "4111 1111 1111 1111", vec![])];
    let fields = vec![number, field(4, "CVV", ""), field(5, "رمز الأمان", "123")];
    let form = node(1, Role::Dialog, "Pay with 4111", fields);

    let snapshot = Snapshot::from_tree(form);

    let listed: Vec<(&str, Option<&str>)> = snapshot
        .elements()
        .iter()
        .map(|element| (element.name.as_str(), element.value.as_deref()))
        .collect();
    assert_eq!(
        listed,
        [
            ("Pay with 4111", None),
            ("Card number", None),
            ("CVV", Some("")),
            ("رمز الأمان", None),
        ]
    );
    // Its place in the list is that of the field after it, too.
    assert_eq!(snapshot.handle(3), Some(ElementHandle(4)));
}

/// As a page's "show password" leaves one: a plain field of the old name.
#[test]
fn a_field_called_a_password_is_one_though_its_app_does_not_say_so() {
    let read = |role, name: &str| {
        let mut field = node(1, role, name, vec![]);
        field.value = Some("hunter2".to_owned());
        let one = Snapshot::from_tree(field).elements()[0].clone();
        (one.state.password, one.value)
    };
    for name in ["Password", "New password *", "كلمة المرور", "كلمة السر"] {
        assert_eq!(read(Role::TextField, name), (true, None), "{name}");
    }
    let shown = (false, Some("hunter2".to_owned()));
    for name in ["Password hint", "Search passwords", "اسم المستخدم"] {
        assert_eq!(read(Role::TextField, name), shown, "{name}");
    }
    assert_eq!(read(Role::Text, "Password"), shown);
    assert_eq!(read(Role::ComboBox, "الرقم السري"), (true, None));

    // A rich text box lists its text as elements of its own.
    let words = node(3, Role::Text, "hunter2", vec![]);
    let bold = node(
        4,
        Role::Group,
        "",
        vec![
            node(5, Role::Text, "hunter2", vec![]),
            node(6, Role::Heading, "hunter2", vec![]),
        ],
    );
    let field = node(2, Role::TextField, "Password", vec![words, bold]);
    let listed = format!("{:?}", Snapshot::from_tree(field).elements());
    assert!(!listed.contains("hunter2"), "{listed}");
}

/// As browsers and custom controls build one: the value is on an element
/// inside the one that has the name, or is the name of one.
#[test]
fn nothing_inside_a_card_field_shows_its_number() {
    const NUMBER: &str = "4111 1111 1111 1111";
    let held = |role| {
        let mut inner = node(3, role, "", vec![]);
        inner.value = Some(NUMBER.to_owned());
        inner
    };
    for outer in [Role::ComboBox, Role::TextField, Role::Other] {
        let inside = vec![
            held(Role::TextField),
            node(4, Role::Group, NUMBER, vec![held(Role::Group)]),
            node(5, Role::Text, "٤١١١-١١١١", vec![]),
            node(6, Role::ListItem, "•••• 1111", vec![]),
            node(7, Role::Heading, NUMBER, vec![]),
        ];
        let snapshot = Snapshot::from_tree(node(2, outer, "Card number", inside));
        for element in snapshot.elements() {
            assert_eq!(element.value, None, "{outer:?}: {element:?}");
        }
        let names = snapshot.elements().iter().map(|one| one.name.as_str());
        let names: Vec<&str> = names.filter(|name| !name.is_empty()).collect();
        assert_eq!(names, ["Card number", "•••• 1111"], "{outer:?}");
    }

    // A part of the window that only has such a name keeps its message.
    let message = node(3, Role::Text, "Your code has expired", vec![]);
    let part = node(2, Role::Other, "Enter the security code", vec![message]);
    let snapshot = Snapshot::from_tree(part);
    let last = snapshot.elements().last().map(|one| one.name.as_str());
    assert_eq!(last, Some("Your code has expired"));
}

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
