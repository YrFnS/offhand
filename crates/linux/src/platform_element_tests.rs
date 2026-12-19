//! Reads one element again, and finds the one with the keyboard, in stock
//! GTK 3 programs on a real X server, through the accessibility bus of a
//! session of the tests' own. Ignored by default; `platform_tests` says how
//! to run them. What they hold of the demos is only this: the Entry Buffer
//! window has a field that shows its text and a password field that hides
//! the same text, and the List Box window has a list of rows.
//!
//! Nothing is done to a window but for two things, each a call of the test
//! itself on the bus, as `platform_read_tests` writes a text into a field:
//! the test puts the keyboard on a field of its own choice (`GrabFocus`),
//! and writes a text into a field (`SetTextContents`).

use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementHandle, Platform, RawElement};

use crate::LinuxPlatform;
use crate::a11y_bus::{self, Named};
use crate::bus::read;
use crate::platform_read_tests::shown;
use crate::platform_tests::{PATIENCE, platform, start_with, turn, wait_for, window_manager};
use crate::tree_tests::flat;

const DEMO: &str = "gtk3-demo";

/// What the app of the element `element` names answers to `member` of
/// `interface` on it, with `body`, as an assistive program asks it.
fn ask_app<B: serde::Serialize + zbus::wire::DynamicType>(
    platform: &LinuxPlatform,
    element: ElementHandle,
    (interface, member): (&str, &str),
    body: &B,
) -> Option<bool> {
    let node = platform.node_of(element).expect("the element's object");
    let (mut bus, _) = a11y_bus::open(&Named::read(None), PATIENCE).expect("the bus");
    let call = bus.method(&node.app, &node.path, interface, member, body);
    let said = bus.answers(&[call.expect("a call")]).expect("an answer");
    read::<bool>(&said[0])
}

/// Puts the keyboard on the element `element` names, and holds the app to
/// have done it.
pub(crate) fn grab_focus(platform: &LinuxPlatform, element: ElementHandle) {
    let asked = ("org.a11y.atspi.Component", "GrabFocus");
    assert_eq!(ask_app(platform, element, asked, &()), Some(true));
}

/// `one` as a read of one element gives it: no children.
fn alone(one: &RawElement) -> RawElement {
    RawElement {
        children: Vec::new(),
        ..one.clone()
    }
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display"]
fn an_element_is_read_again_and_the_one_with_the_keyboard_is_found_and_no_password_is_read() {
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let title = "Entry Buffer";
    let _entries = start_with(DEMO, &["--run=entry_buffer"]);
    let (window, tree) = shown(&mut platform, |window| window.title == title);
    // The demo's two fields show one text, and one of them hides it.
    let secret = "offhand-test-secret";
    let first = flat(&tree)
        .into_iter()
        .find(|one| one.role == Role::TextField);
    let first = first.expect("a field of the demo").handle;
    let editable = ("org.a11y.atspi.EditableText", "SetTextContents");
    assert_eq!(ask_app(&platform, first, editable, &secret), Some(true));
    let tree = platform
        .snapshot(window.handle)
        .expect("the window is read");
    let all = flat(&tree);

    // Every element reads again as the snapshot listed it, but for which
    // one has the keyboard, which a window manager may still be giving.
    let unfocused = |one: &RawElement| {
        let mut one = alone(one);
        one.state.focused = false;
        one
    };
    for one in &all {
        let again = platform.element(one.handle).expect("the element is read");
        assert_eq!(unfocused(&again), unfocused(one), "{:?}", one.name);
    }
    println!(
        "RAN: {} elements of {title:?} each read again as the snapshot had them",
        all.len()
    );

    let fields: Vec<&&RawElement> = all
        .iter()
        .filter(|one| one.role == Role::TextField)
        .collect();
    let plain = fields
        .iter()
        .find(|one| !one.state.password && one.value.is_some());
    let plain = plain.expect("a field that shows its text");
    let hidden = fields.iter().find(|one| one.state.password);
    let hidden = hidden.expect("a field that hides it");
    assert_eq!(plain.value.as_deref(), Some(secret));
    let again = platform.element(hidden.handle).expect("the field is read");
    assert!(again.state.password && again.value.is_none());
    assert!(!format!("{again:?}").contains(secret));
    println!("RAN: the password field reads again with its value unread");

    // The keyboard on the field that shows its text, then on the one that
    // hides it. The element found carries no handle that names an element.
    grab_focus(&platform, plain.handle);
    let found = wait_for(|| platform.focused(window.handle).ok().flatten());
    let found = found.expect("an element of the window has the keyboard");
    assert_eq!((found.role, found.bounds), (Role::TextField, plain.bounds));
    assert_eq!(found.value, None, "no text is read to find the keyboard");
    assert!(found.state.focused && !found.state.password && found.children.is_empty());
    assert_eq!(found.handle, ElementHandle(0));
    grab_focus(&platform, hidden.handle);
    let found = wait_for(|| {
        let found = platform.focused(window.handle).ok().flatten();
        found.filter(|found| found.bounds == hidden.bounds)
    });
    let found = found.expect("the password field has the keyboard");
    assert!(found.state.password && found.value.is_none());
    assert!(!format!("{found:?}").contains(secret));
    println!(
        "RAN: the field that has the keyboard is found, and a password field's value is not read"
    );

    // A new snapshot of the window ends the handles of the one before, and
    // a handle nothing gave out names nothing.
    platform
        .snapshot(window.handle)
        .expect("the window is read again");
    for old in [
        plain.handle,
        hidden.handle,
        ElementHandle(0),
        ElementHandle(u64::MAX),
    ] {
        let stale = platform.element(old).expect_err("a handle of no snapshot");
        assert_eq!(stale.code, ErrorCode::StaleRef, "{old:?}");
    }
    println!("RAN: the handles of an earlier snapshot, and unknown ones, are stale_ref");
}

#[test]
#[ignore = "starts a window manager and two GTK demos on the X display"]
fn the_keyboard_is_in_one_window_and_an_element_of_a_closed_window_is_gone() {
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let lists = start_with(DEMO, &["--run=listbox"]);
    let (list, tree) = shown(&mut platform, |window| window.title == "List Box");
    let rows = flat(&tree).into_iter().find(|one| one.role == Role::List);
    let rows = rows.expect("the list of the demo").handle;
    platform.element(rows).expect("the list is read");

    // A field of a second window takes the keyboard. Whether a window
    // manager gives it to a window that opens is its own business: openbox
    // did in one run of this test and not in the next.
    let _entries = start_with(DEMO, &["--run=entry_buffer"]);
    let (entry, fields) = shown(&mut platform, |window| window.title == "Entry Buffer");
    let field = flat(&fields)
        .into_iter()
        .find(|one| one.role == Role::TextField);
    grab_focus(&platform, field.expect("a field of the demo").handle);
    let has_it = wait_for(|| platform.focused(entry.handle).ok().flatten());
    let has_it = has_it.expect("the window whose field took the keyboard has it");
    assert!(has_it.state.focused && has_it.bounds.is_some());
    let elsewhere = wait_for(|| platform.focused(list.handle).ok().filter(Option::is_none));
    assert!(elsewhere.is_some(), "the keyboard is in the other window");
    println!("RAN: the keyboard is in the window whose field took it, and the other has none");

    // The app ends and takes its window with it.
    drop(lists);
    let closed = wait_for(|| {
        let listed = platform.windows().ok()?;
        (!listed.iter().any(|window| window.handle == list.handle)).then_some(())
    });
    assert!(closed.is_some(), "the closed window is still listed");
    let gone = platform.element(rows).expect_err("its window is gone");
    assert_eq!(gone.code, ErrorCode::StaleRef, "{gone:?}");
    let gone = platform
        .focused(list.handle)
        .expect_err("its window is gone");
    assert_eq!(gone.code, ErrorCode::StaleRef, "{gone:?}");
    println!("RAN: once its window is closed, an element of it and its keyboard are stale_ref");
}
