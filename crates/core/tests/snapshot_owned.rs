//! A snapshot of a window with the windows it owns: what is in front of
//! the window is printed first, under one line each, and a window that
//! owns none prints what it printed before there was such a thing.

use offhand_core::config::Limits;
use offhand_core::perception::{Filter, Role, Snapshot};
use offhand_core::platform::{ElementHandle, RawElement, WindowHandle};
use serde_json::json;

const WINDOW: WindowHandle = WindowHandle(1);
const MENU: WindowHandle = WindowHandle(2);
const DIALOG: WindowHandle = WindowHandle(3);
const TIP: WindowHandle = WindowHandle(4);

fn node(handle: u64, role: Role, name: &str, children: Vec<RawElement>) -> RawElement {
    let mut node = RawElement::new(ElementHandle(handle), role, name);
    node.children = children;
    node
}

fn window() -> RawElement {
    let mut help = node(11, Role::MenuItem, "Help", Vec::new());
    help.capabilities.expand = true;
    let mut go = node(12, Role::Button, "Go", Vec::new());
    go.capabilities.press = true;
    node(10, Role::Window, "App", vec![help, go])
}

/// A menu, a dialog and a tooltip of `window()`, front first.
fn owned() -> Vec<(WindowHandle, RawElement)> {
    let items = vec![
        node(21, Role::MenuItem, "Contents", Vec::new()),
        node(22, Role::MenuItem, "About", Vec::new()),
    ];
    let mut ok = node(32, Role::Button, "OK", Vec::new());
    ok.capabilities.press = true;
    let about = vec![node(31, Role::Text, "Version 1", Vec::new()), ok];
    vec![
        (MENU, node(20, Role::Menu, "Help", items)),
        (DIALOG, node(30, Role::Window, "About", about)),
        (TIP, node(40, Role::Text, "Opens the help", Vec::new())),
    ]
}

fn text(snapshot: &Snapshot, limits: &Limits) -> String {
    let view = snapshot.view(&Filter::default(), limits);
    view.expect("no subtree is named").to_text()
}

#[test]
fn a_window_that_owns_none_is_the_snapshot_it_was() {
    let alone = Snapshot::with_owned(WINDOW, Vec::new(), window());
    assert_eq!(alone, Snapshot::from_tree(window()));
    let view = alone.view(&Filter::default(), &Limits::default()).unwrap();
    assert_eq!(
        view.to_text(),
        text(&Snapshot::from_tree(window()), &Limits::default())
    );
    assert!(view.to_json().get("owned").is_none());
    assert_eq!(alone.owned(1), None);
}

#[test]
fn what_a_window_owns_is_printed_first_under_its_line() {
    let snapshot = Snapshot::with_owned(WINDOW, owned(), window());
    let golden = include_str!("golden/snapshot_owned.txt").replace("\r\n", "\n");
    assert_eq!(text(&snapshot, &Limits::default()), golden);

    // Each element says which owned window holds it, and its owner.
    assert_eq!(snapshot.owned(2), Some((MENU, WINDOW)));
    assert_eq!(snapshot.owned(6), Some((DIALOG, WINDOW)));
    assert_eq!(snapshot.owned(7), Some((TIP, WINDOW)));
    assert_eq!(snapshot.owned(8), None);
    assert_eq!(snapshot.owned_of(ElementHandle(32)), Some(DIALOG));
    assert_eq!(snapshot.owned_of(ElementHandle(12)), None);
    assert_eq!(snapshot.handle(6), Some(ElementHandle(32)));

    let view = snapshot.view(&Filter::default(), &Limits::default());
    let json = view.unwrap().to_json();
    let parts = json!([
        { "kind": "menu", "first": 1, "last": 3 },
        { "kind": "dialog", "first": 4, "last": 6 },
        { "kind": "window", "first": 7, "last": 7 },
    ]);
    assert_eq!(json["owned"], parts);
    assert_eq!(json["total"], 10);
}

#[test]
fn the_cut_drops_the_window_before_what_is_in_front_of_it() {
    let snapshot = Snapshot::with_owned(WINDOW, owned(), window());
    let limits = Limits {
        snapshot_elements: 8,
        ..Limits::default()
    };
    let cut = text(&snapshot, &limits);
    let whole = text(&snapshot, &Limits::default());
    // Everything in front is there, then the window as far as the cap goes.
    let kept: Vec<&str> = whole.lines().take(12).collect();
    assert_eq!(
        cut,
        format!("{}\ncut after #8: 8 of 10 elements\n", kept.join("\n"))
    );
}

#[test]
fn a_part_the_filter_leaves_nothing_of_prints_no_line() {
    let snapshot = Snapshot::with_owned(WINDOW, owned(), window());
    let buttons = Filter {
        role: Some(Role::Button),
        ..Filter::default()
    };
    let view = snapshot.view(&buttons, &Limits::default()).unwrap();
    assert_eq!(
        view.to_text(),
        "dialog in front of the window:\n #6 button \"OK\" click\nthe window behind it:\n #10 \
         button \"Go\" click\n"
    );
}
