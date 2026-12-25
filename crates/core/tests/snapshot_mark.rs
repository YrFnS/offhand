//! The mark of a snapshot: the same for two readings exactly when a ref
//! means the same in both.

use offhand_core::perception::{Bounds, Role, Snapshot};
use offhand_core::platform::{ElementHandle, MadeBy, RawElement, WindowHandle};

/// The window the trees below are read from, unless a test says another.
const WINDOW: WindowHandle = WindowHandle(1);

fn node(role: Role, name: &str, children: Vec<RawElement>) -> RawElement {
    let mut node = RawElement::new(ElementHandle(0), role, name);
    node.children = children;
    node
}

/// A sign-in window: #2 a field, #3 a password field, #4 a button.
fn tree() -> RawElement {
    node(
        Role::Window,
        "Sign in",
        vec![
            node(Role::TextField, "User", vec![]),
            node(Role::TextField, "Password", vec![]),
            node(Role::Button, "OK", vec![]),
        ],
    )
}

/// The mark of `tree` after `change`.
fn mark(change: impl FnOnce(&mut RawElement)) -> String {
    let mut tree = tree();
    change(&mut tree);
    Snapshot::from_tree(tree).mark(WINDOW, MadeBy::Unknown)
}

/// A mark is printed by one run and compared by another, which may be a
/// later release: the value for one tree in one window never changes.
///
/// The values come from FNV-1a 64 written a second time, in Python, over
/// `struct.pack("<Q", handle)` and then, per element in the order of its
/// id, `struct.pack("<I", id) + role + b"\xff" + name + b"\xff"`: offset
/// 0xcbf29ce484222325, and per byte `(hash ^ byte) * 0x100000001b3` cut to
/// 64 bits.
#[test]
fn the_mark_of_a_tree_in_a_window_is_fixed_for_good() {
    assert_eq!(mark(|_| {}), "9ee6288c90e2e3f8");
    let empty = Snapshot::from_tree(node(Role::Window, "", vec![]));
    assert_eq!(empty.mark(WINDOW, MadeBy::Unknown), "a22faed54a33810b");
}

/// Two windows can show the same tree, as two apps do with one common
/// dialog: a ref read from one names nothing in the other.
#[test]
fn the_same_tree_in_another_window_has_another_mark() {
    let in_window =
        |handle| Snapshot::from_tree(tree()).mark(WindowHandle(handle), MadeBy::Unknown);
    assert_eq!(in_window(1), "9ee6288c90e2e3f8");
    assert_eq!(in_window(2), "187eeb6e80ad1d99");
    // Every byte of the handle counts, in a fixed order.
    assert_eq!(in_window(0x0102_0304_0506_0708), "295c9e9e4c423093");
    assert_eq!(in_window(0x0807_0605_0403_0201), "06fd4c43b235bb5b");
}

/// An OS gives the handle of a window that closed to a new one, which can show
/// the same elements, as the same app does when it is started again.
#[test]
fn the_same_tree_in_a_window_of_another_process_has_another_mark() {
    let by = |id, started| {
        let made = MadeBy::Process { id, started };
        Snapshot::from_tree(tree()).mark(WINDOW, made)
    };
    // `struct.pack("<IQ", id, started)` after the handle.
    assert_eq!(by(0x0102_0304, 0x0102_0304_0506_0708), "7336b3e3c6491384");
    assert_eq!(by(7, 100), by(7, 100));
    assert_ne!(by(7, 100), by(8, 100));
    // The id of a process that ended goes to a new one as well.
    assert_ne!(by(7, 100), by(7, 101));
    assert_ne!(by(7, 100), mark(|_| {}));
}

#[test]
fn what_a_ref_rests_on_changes_the_mark() {
    let same = mark(|_| {});
    let changed = [
        mark(|tree| tree.children[2].name = "Cancel".to_owned()),
        mark(|tree| tree.children[2].role = Role::Link),
        mark(|tree| tree.children.swap(0, 2)),
        mark(|tree| _ = tree.children.pop()),
        mark(|tree| tree.children.push(node(Role::Text, "", vec![]))),
        // One name must not run into the next.
        mark(|tree| {
            tree.children[0].name = "UserPassword".to_owned();
            tree.children[1].name = String::new();
        }),
    ];
    for (index, mark) in changed.iter().enumerate() {
        assert_ne!(*mark, same, "change {index}");
    }
}

/// These change while every ref still names the same element, and a value
/// can be what a person typed.
#[test]
fn what_is_volatile_or_private_leaves_the_mark_alone() {
    let same = mark(|_| {});
    let kept = [
        mark(|tree| tree.children[0].state.focused = true),
        mark(|tree| tree.children[0].value = Some("sam".to_owned())),
        mark(|tree| {
            tree.children[1].state.password = true;
            tree.children[1].value = Some("hunter2".to_owned());
        }),
        mark(|tree| tree.children[2].state.enabled = false),
        mark(|tree| tree.children[2].capabilities.press = true),
        mark(|tree| tree.children[2].handle = ElementHandle(9)),
        mark(|tree| {
            tree.bounds = Some(Bounds {
                x: -5,
                y: 5,
                width: 640,
                height: 480,
            });
        }),
    ];
    for (index, mark) in kept.iter().enumerate() {
        assert_eq!(*mark, same, "change {index}");
    }
}
