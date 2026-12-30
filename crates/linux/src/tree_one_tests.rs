//! The read of one element again, and the search for the one with the
//! keyboard, against an app that answers as in `tree_tests`.

use std::sync::Arc;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{ElementHandle, RawElement};
use zbus::message::Message;

use crate::bus::{Bus, DAEMON};
use crate::bus_tests::{Fake, LIMIT};
use crate::gone::APP_GONE;
use crate::keyboard::read_focused;
use crate::tree::{Kept, read_one};
use crate::tree_tests::{APP, ENTRY, SHOWN, Thing, a_window, app, node, says};

/// The state bits `FOCUSED` and `CHECKED`.
const FOCUSED: u64 = 1 << 12;
const CHECKED: u64 = 1 << 4;

const HANDLE: ElementHandle = ElementHandle(77);

fn kept(path: &str, password: bool) -> Kept {
    Kept {
        node: node(path),
        password,
        parent_selects: false,
        pane: None,
        reads_text: false,
        placeless: false,
    }
}

fn one(fake: &Fake, kept: &Kept) -> Result<RawElement, Error> {
    let mut bus = Bus::open(&fake.door(), LIMIT)?;
    read_one(&mut bus, kept, HANDLE)
}

/// The element of `/frame` that has the keyboard in the app on `fake`.
fn focused(fake: &Fake) -> Result<Option<RawElement>, Error> {
    let mut bus = Bus::open(&fake.door(), LIMIT)?;
    read_focused(&mut bus, node("/frame"), 100, ElementHandle(0))
}

/// `a_window` with `states` for the element at `path`.
fn with(path: &str, states: u64) -> Vec<Thing> {
    let mut things = a_window();
    let thing = things.iter_mut().find(|thing| thing.path == path);
    thing.expect("a thing of the window").states = states;
    things
}

#[test]
fn an_element_is_read_again_as_its_app_says_it_is_now() {
    let fake = app("one", a_window());
    let entry = one(&fake, &kept("/entry", false)).expect("the entry is read");
    assert_eq!((entry.handle, entry.role), (HANDLE, Role::TextField));
    assert_eq!(entry.value.as_deref(), Some("entry"));
    assert!(entry.capabilities.set_value && entry.children.is_empty());
    assert!(entry.bounds.is_some());
    let asked = |path: &str| fake.calls().iter().any(|call| call.contains(path));
    // Nothing but the element is asked about: not the window, not its children.
    assert!(!asked("/frame") && !asked("GetChildren"));

    let before = one(&fake, &kept("/box", false)).expect("the box is read");
    let after = app("one-checked", with("/box", SHOWN | CHECKED));
    let after = one(&after, &kept("/box", false)).expect("the box is read again");
    assert_eq!(
        (before.state.checked, after.state.checked),
        (Some(false), Some(true))
    );
    assert_eq!((before.name.as_str(), before.value), ("checkbutton", None));
}

#[test]
fn what_a_snapshot_took_for_a_password_field_stays_one_and_is_never_read() {
    let never_read = |fake: &Fake| fake.calls().iter().all(|call| !call.ends_with("GetText"));
    let fake = app("password", a_window());
    // The field itself, and one part of it the snapshot marked as it.
    let field = one(&fake, &kept("/secret", false)).expect("the field is read");
    let inside = one(&fake, &kept("/secret/inside", true)).expect("a part is read");
    for hidden in [field, inside] {
        assert!(hidden.state.password && hidden.value.is_none());
    }
    assert!(never_read(&fake));

    // An element the snapshot took for one, whose app now says it is plain
    // text, is still one.
    let mut things = a_window();
    things[6].path = "/changed";
    let fake = app("changed", things);
    let still = one(&fake, &kept("/changed", true)).expect("the element is read");
    assert!(still.state.password && still.value.is_none());
    assert!(never_read(&fake));
}

#[test]
fn an_element_or_an_app_that_is_gone_is_a_stale_reference() {
    let fake = app("unknown", a_window());
    let failed = one(&fake, &kept("/closed", false)).expect_err("no such object");
    assert_eq!(failed.code, ErrorCode::StaleRef);

    // One its app destroyed and still answers for, as GTK 3 does: its
    // role is the old one and it has no state at all.
    let fake = app("destroyed", with("/entry", 0));
    let failed = one(&fake, &kept("/entry", false)).expect_err("destroyed");
    assert_eq!(failed.code, ErrorCode::StaleRef);

    for name in APP_GONE {
        let things = Arc::new(a_window());
        let fake = Fake::start("left", move |call| {
            let header = call.header();
            if header.path()?.as_str() != "/entry" {
                return says(&things, call);
            }
            let gone = Message::error(&header, name).sender(DAEMON);
            gone.build(&"no such connection").ok()
        });
        let failed = one(&fake, &kept("/entry", false)).expect_err("the app left");
        assert_eq!(failed.code, ErrorCode::StaleRef, "{name}");
    }
}

#[test]
fn the_element_with_the_keyboard_is_found_with_no_value_and_no_children() {
    let fake = app("focus", with("/entry", ENTRY | FOCUSED));
    let found = focused(&fake).expect("the window is read");
    let found = found.expect("an element has the keyboard");
    assert_eq!(
        (found.handle, found.role),
        (ElementHandle(0), Role::TextField)
    );
    assert!(found.state.focused && found.children.is_empty());
    // No text is asked for, the found element's neither: it may be a whole
    // document, and core judges the element by what it is. Nothing deeper
    // than its level is listed.
    assert_eq!(found.value, None);
    let calls = fake.calls();
    let texts = calls
        .iter()
        .filter(|call| call.ends_with("GetText"))
        .count();
    assert_eq!(texts, 0, "{calls:#?}");
    assert!(
        !calls.iter().any(|call| call.contains("/secret/")),
        "{calls:#?}"
    );
}

#[test]
fn nobody_with_the_keyboard_is_none_and_a_field_inside_a_password_is_unread() {
    let fake = app("nobody", a_window());
    assert!(focused(&fake).expect("the window is read").is_none());

    let mut things = a_window();
    things[6].states = ENTRY | FOCUSED;
    let fake = app("deep", things);
    let found = focused(&fake).expect("the window is read");
    let found = found.expect("the part of the password field has the keyboard");
    assert!(found.state.password && found.value.is_none());
    assert!(
        fake.calls()
            .iter()
            .all(|call| !call.contains("/secret/inside GetText"))
    );
}

#[test]
fn a_window_its_app_no_longer_knows_has_no_focused_element_to_read() {
    let fake = app("closed", Vec::new());
    let failed = focused(&fake).expect_err("no such frame");
    assert_eq!(failed.code, ErrorCode::StaleRef);
}

#[test]
fn what_an_element_can_do_is_read_from_the_names_its_toolkit_gives_its_actions() {
    let fake = app("names", with("/box", SHOWN | 1 << 22));
    let boxed = one(&fake, &kept("/box", false)).expect("the box is read");
    assert!(boxed.capabilities.toggle && boxed.capabilities.press);
    let calls = fake.calls();
    // The names, which no language changes; not `GetActions`, which gives
    // them translated.
    assert!(
        calls.contains(&format!("{APP} /box Get NActions")),
        "{calls:#?}"
    );
    assert!(calls.contains(&format!("{APP} /box GetName")), "{calls:#?}");
    assert!(
        calls.iter().all(|call| !call.ends_with("GetActions")),
        "{calls:#?}"
    );

    // Selected through its parent, which the snapshot said offers it.
    assert!(!boxed.capabilities.select);
    let under = Kept {
        parent_selects: true,
        ..kept("/box", false)
    };
    assert!(one(&fake, &under).expect("read").capabilities.select);
    // An element with no state at all is gone, whatever it names.
    let gone = app("names-gone", with("/box", 0));
    let failed = one(&gone, &kept("/box", false)).expect_err("destroyed");
    assert_eq!(failed.code, ErrorCode::StaleRef);
}

#[test]
fn a_button_that_opens_a_menu_is_told_by_its_children_and_has_nothing_to_press() {
    let button = |path, role, children| Thing {
        path,
        role,
        states: SHOWN,
        offers: &["Action", "Component"],
        actions: &["click"],
        extents: (15, 396, 108, 21),
        children,
        ..Thing::default()
    };
    let child = |path, role| Thing {
        path,
        role,
        states: SHOWN,
        extents: (15, 396, 108, 21),
        ..Thing::default()
    };
    let things = vec![
        button("/plain", 43, &[]),
        button("/toggle", 62, &[]),
        // GTK 3 lists a menu button's menu below it, and an expander's
        // content, which is no menu, the same way.
        button("/menubtn", 62, &["/item"]),
        child("/item", 35),
        button("/expander", 62, &["/words"]),
        child("/words", 29),
        // A menu button with a popover has no child, and is a plain toggle
        // button to the bus: it did not grab, and it is pressed.
        button("/popover", 62, &[]),
    ];
    let fake = app("menus", things);
    let pressable = |path| {
        one(&fake, &kept(path, false))
            .expect("read")
            .capabilities
            .press
    };
    assert!(pressable("/plain") && pressable("/toggle") && pressable("/popover"));
    assert!(pressable("/expander"));
    assert!(!pressable("/menubtn"));
    let menu = one(&fake, &kept("/menubtn", false))
        .expect("read")
        .capabilities;
    assert!(!menu.toggle && !menu.expand);
}
