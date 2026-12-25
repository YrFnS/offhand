use zbus::Variant;

use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member};
use crate::tree::read_tree;
use crate::tree_tests::{SHOWN, Thing, node, says};

/// The toolkit GTK 3 names, and the one Chromium does.
const GTK: &str = "gtk";
const CHROMIUM: &str = "Chromium";

/// Whether the window whose root has `role` and these children is said to
/// keep its page back, when `most` elements are read.
fn withheld(
    toolkit: &'static str,
    role: u32,
    children: &'static [&'static str],
    most: usize,
) -> bool {
    let thing = |path, role, children| Thing {
        path,
        role,
        children,
        states: SHOWN,
        ..Thing::default()
    };
    let things = vec![
        thing("/frame", role, children),
        thing("/bar", 39, &["/page"]),
        thing("/page", 95, &[]),
        thing("/button", 43, &[]),
    ];
    let fake = Fake::start("page", move |call| {
        let header = call.header();
        let root = header.path()?.as_str() == "/org/a11y/atspi/accessible/root";
        let property = call.body().deserialize::<(String, String)>();
        let property = property.map(|(_, property)| property).unwrap_or_default();
        if root && member(call) == "Get" && property == "ToolkitName" {
            return back(call, &Variant::from(toolkit));
        }
        says(&things, call)
    });
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus");
    let read = read_tree(&mut bus, node("/frame"), most, &mut 1);
    read.expect("the tree is read").0.state.page_withheld
}

#[test]
fn a_chromium_window_with_no_page_in_it_is_told_from_any_other() {
    assert!(withheld(CHROMIUM, 23, &[], 100));
    assert!(withheld(CHROMIUM, 23, &["/button"], 100));
    // Its page is there, however deep.
    assert!(!withheld(CHROMIUM, 23, &["/button", "/bar"], 100));
    // It may be among what was not read, which is said by itself.
    assert!(!withheld(CHROMIUM, 23, &["/button", "/bar"], 2));
    // A dialog of it, and a window of another toolkit.
    assert!(!withheld(CHROMIUM, 16, &["/button"], 100));
    assert!(!withheld(GTK, 23, &["/button"], 100));
}
