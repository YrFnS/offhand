//! What a snapshot prints of a window with more elements than one read of
//! it takes: a search that finds nothing would read as if nothing were
//! there.

use offhand_core::config::Limits;
use offhand_core::perception::{Bounds, Filter, Role, Snapshot, View};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{ElementHandle, RawElement, Window, WindowHandle};

const NOTE: &str = "the window has more elements than one read takes: the rest are in no snapshot, \
                    and no search or name finds them; close or fold what is not needed in it, and \
                    observe again\n";

/// A window as the platform reads it, to its end or not.
fn large(elements_unread: bool) -> Snapshot {
    let named = |id, role, name: &str| RawElement::new(ElementHandle(id), role, name);
    let mut root = named(1, Role::Window, "Sheet");
    root.children = vec![named(2, Role::Button, "Sort")];
    root.state.elements_unread = elements_unread;
    let window = Window {
        handle: WindowHandle(7),
        app: "sheet".to_owned(),
        title: "Sheet".to_owned(),
        bounds: Bounds {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        },
        focused: true,
    };
    let mut fake = FakePlatform::new();
    fake.set_window(window, root);
    Snapshot::read(&mut fake, WindowHandle(7)).expect("the window is scripted")
}

fn view<'a>(snapshot: &'a Snapshot, text: Option<&str>) -> View<'a> {
    let filter = Filter {
        text: text.map(str::to_owned),
        ..Filter::default()
    };
    let view = snapshot.view(&filter, &Limits::default());
    view.expect("the filter names no id")
}

#[test]
fn a_window_that_was_not_read_to_its_end_says_so_whatever_is_searched() {
    let snapshot = large(true);
    let all = view(&snapshot, None);
    let lines = "#1 window \"Sheet\"\n #2 button \"Sort\"\n";
    assert_eq!(all.to_text(), format!("{lines}{NOTE}"));
    let json = all.to_json();
    assert_eq!(json["elements_unread"], true);
    assert_eq!(json["elements"][0]["state"]["elements_unread"], true);
    assert_eq!(json["elements"][1]["state"].get("elements_unread"), None);
    assert_eq!(view(&snapshot, Some("Total")).to_text(), NOTE);
}

#[test]
fn a_window_that_was_read_whole_says_nothing_of_it() {
    let snapshot = large(false);
    let all = view(&snapshot, None);
    assert!(!all.to_text().contains(NOTE));
    let json = all.to_json();
    assert_eq!(json.get("elements_unread"), None);
    assert_eq!(json["elements"][0]["state"].get("elements_unread"), None);
}
