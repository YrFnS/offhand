//! What is told as open in front of a window, and a list of only that.

use super::{Bounds, Filter, Role, Snapshot, surfaces_json, surfaces_named};
use crate::config::Limits;
use crate::platform::{ElementHandle, RawElement, WindowHandle};

const CHARS: usize = 40;

fn node(role: Role, name: &str, at: (i32, i32, u32, u32), children: Vec<RawElement>) -> RawElement {
    let mut node = RawElement::new(ElementHandle(0), role, name);
    let (x, y, width, height) = at;
    node.bounds = (width > 0).then_some(Bounds {
        x,
        y,
        width,
        height,
    });
    node.children = children;
    node
}

fn item(name: &str, x: i32, y: i32) -> RawElement {
    node(Role::MenuItem, name, (x, y, 60, 20), Vec::new())
}

fn window(children: Vec<RawElement>) -> RawElement {
    node(Role::Window, "Shop", (0, 0, 800, 600), children)
}

/// A menu bar, as every window with one lists it.
fn bar() -> RawElement {
    let items = vec![item("File", 0, 0), item("Edit", 60, 0)];
    node(Role::Menu, "", (0, 0, 800, 20), items)
}

fn told(snapshot: &Snapshot) -> Option<String> {
    surfaces_named(&snapshot.surfaces(), CHARS)
}

fn ids(snapshot: &Snapshot, filter: &Filter) -> Vec<u32> {
    let view = snapshot.view(filter, &Limits::default()).unwrap();
    view.elements().iter().map(|element| element.id).collect()
}

#[test]
fn a_window_with_nothing_open_names_nothing() {
    let save = node(Role::Button, "Save", (0, 40, 60, 20), Vec::new());
    let snapshot = Snapshot::from_tree(window(vec![bar(), save]));
    assert_eq!(told(&snapshot), None);
    let open = Filter {
        surfaces: true,
        ..Filter::default()
    };
    assert_eq!(ids(&snapshot, &open), Vec::<u32>::new());
}

#[test]
fn owned_windows_are_named_front_first_with_their_numbers() {
    let menu = vec![item("Copy", 10, 10), item("Paste", 10, 30)];
    let owned = vec![
        node(Role::Menu, "Edit", (10, 10, 60, 40), menu),
        node(Role::Window, "Save \"it\"?", (50, 50, 200, 100), Vec::new()),
        node(Role::List, "", (90, 90, 50, 50), vec![item("One", 90, 90)]),
    ];
    let owned = owned.into_iter().zip(2..);
    let owned = owned.map(|(tree, handle)| (WindowHandle(handle), tree));
    let snapshot = Snapshot::with_owned(WindowHandle(1), owned.collect(), window(vec![bar()]));
    let all = "menu \"Edit\" #1-#3, dialog \"Save \\\"it\\\"?\" #4, list #5-#6";
    assert_eq!(told(&snapshot).as_deref(), Some(all));
    let json = surfaces_json(&snapshot.surfaces(), CHARS);
    let first = serde_json::json!({ "kind": "menu", "name": "Edit", "first": 1, "last": 3 });
    assert_eq!(json[0], first);
    assert_eq!(json.as_array().map(Vec::len), Some(3));
    // Only what is in them is listed, and other filters go on top.
    let open = |role| Filter {
        surfaces: true,
        role,
        ..Filter::default()
    };
    let (every, items) = (ids(&snapshot, &open(None)), open(Some(Role::MenuItem)));
    assert_eq!(every, [1, 2, 3, 4, 5, 6]);
    assert_eq!(ids(&snapshot, &items), [2, 3, 6]);
}

#[test]
fn what_an_app_draws_in_its_window_is_named_while_it_is_shown() {
    let items = || vec![item("Red", 100, 100), item("Blue", 100, 120)];
    let menu = node(Role::Menu, "Colour", (100, 100, 60, 40), items());
    let ok = node(Role::Button, "OK", (310, 310, 60, 20), Vec::new());
    let asks = node(
        Role::Dialog,
        "Leave the page?",
        (300, 300, 200, 100),
        vec![ok],
    );
    // One that is closed has no place, or one outside the window.
    let closed = node(Role::Dialog, "Closed", (0, 0, 0, 0), Vec::new());
    let away = node(Role::Dialog, "Away", (900, 0, 200, 100), Vec::new());
    let page = node(
        Role::Document,
        "Shop",
        (0, 20, 800, 580),
        vec![menu, asks, closed, away],
    );
    let snapshot = Snapshot::from_tree(window(vec![bar(), page]));
    let all = "menu \"Colour\" #6-#8, dialog \"Leave the page?\" #9-#10";
    assert_eq!(told(&snapshot).as_deref(), Some(all));
}
