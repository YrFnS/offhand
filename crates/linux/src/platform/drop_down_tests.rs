//! A drop-down list that is a window of its own, against an app made up of
//! what LibreOffice's says of one. It is ignored by default;
//! `platform_tests` says how to run it and what it needs.

use std::process;

use offhand_core::platform::{Platform, WindowHandle};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode, Window as Id};
use x11rb::wrapper::ConnectionExt as _;
use zbus::Variant;
use zbus::wire::ObjectPath;

use super::owned_tests::{dialog_of, popup_of};
use crate::bus_tests::{Fake, LIMIT, back, member};
use crate::capture_tests::{done, listed, stay_connected};
use crate::platform_tests::{PATIENCE, platform, turn, window_manager};
use crate::tree_tests::{APP, SHOWN, Thing, says};
use crate::window_control_tests::shown;
use crate::x11::Desktop;

const ACTIVE: u64 = 1 << 1;

/// An app of this process with one frame, which has no name and is where
/// `popup_of` puts a window. What is in the frame is a child of `parent`.
fn app(test: &str, states: u64, parent: &'static str) -> Fake {
    let root = Thing {
        path: "/root",
        children: &["/list"],
        ..Thing::default()
    };
    let list = Thing {
        path: "/list",
        role: 69,
        states,
        extents: (100, 100, 300, 200),
        children: &["/content"],
        ..Thing::default()
    };
    let things = [root, list];
    Fake::start(test, move |call| {
        let header = call.header();
        let path = header.path()?.as_str();
        match (member(call).as_str(), path) {
            ("GetConnectionUnixProcessID", _) => back(call, &process::id()),
            ("Get", "/content") => {
                let parent = ObjectPath::try_from(parent).ok()?;
                back(call, &Variant::from((APP, parent)))
            }
            _ => says(&things, call),
        }
    })
}

/// Makes `address` the accessibility bus of the display.
pub(super) fn name_bus(own: &Desktop, address: &str) {
    let (bus, kind) = (own.atoms.AT_SPI_BUS, AtomEnum::STRING);
    let conn = own.conn();
    done(conn.change_property8(PropMode::REPLACE, own.root, bus, kind, address.as_bytes()));
}

#[test]
#[ignore = "starts a window manager on the X display and opens windows of its own"]
fn a_list_with_a_frame_of_its_own_is_owned_and_has_the_keyboard_while_it_is_active() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let bus = own.property(own.root, own.atoms.AT_SPI_BUS, 1024);
    let bus = bus.expect("the property").expect("the root window").value;
    let [main, dialog] = [shown(&own), shown(&own)];
    dialog_of(&own, dialog, main);
    let _window_manager = window_manager(&mut platform);
    let handle = |id: Id| WindowHandle(id.into());
    listed(&mut platform, |window| window.handle == handle(main));

    let list = popup_of(&own, dialog);
    let atoms = own.atoms;
    let (property, combo) = (atoms._NET_WM_WINDOW_TYPE, atoms._NET_WM_WINDOW_TYPE_COMBO);
    let conn = own.conn();
    done(conn.change_property32(PropMode::REPLACE, list, property, AtomEnum::ATOM, &[combo]));
    let look = |platform: &mut crate::LinuxPlatform| {
        // The listing keeps the handle of a list that is open.
        let owned = platform.owned(handle(main)).expect("the owned windows");
        platform.windows().expect("the windows are listed");
        let placed = platform.shows_at(handle(list), 150, 150);
        let keyboard = platform.keyboard_in(handle(main)).expect("the keyboard");
        // What it covers is the dialog's to click only while it is not owned.
        let covers = platform.popup_at(handle(dialog), 150, 150);
        (owned, placed.is_ok(), keyboard == handle(list), covers)
    };
    let (both, only) = (vec![handle(list), handle(dialog)], vec![handle(dialog)]);

    let active = app("list-active", SHOWN | ACTIVE, "/list");
    name_bus(&own, &active.address());
    assert_eq!(look(&mut platform), (both.clone(), true, true, Ok(false)));
    let beside = app("list-beside", SHOWN, "/list");
    name_bus(&own, &beside.address());
    assert_eq!(look(&mut platform), (both, true, false, Ok(false)));
    // A menu GTK has in the tree of its window, below the combo box.
    let below = app("list-below", SHOWN | ACTIVE, "/combo");
    name_bus(&own, &below.address());
    assert_eq!(look(&mut platform), (only.clone(), false, false, Ok(true)));
    // Its app has no frame for it.
    let absent = Fake::start("list-absent", |call| says(&[], call));
    name_bus(&own, &absent.address());
    assert_eq!(look(&mut platform), (only.clone(), false, false, Ok(true)));

    // An app that does not answer is not taken for one with no list open.
    let hung = Fake::start("list-hung", |call| match member(call).as_str() {
        "GetNameOwner" => says(&[], call),
        _ => None,
    });
    name_bus(&own, &hung.address());
    let patience = std::mem::replace(&mut platform.request, LIMIT);
    assert!(platform.owned(handle(main)).is_err());
    assert!(platform.popup_at(handle(dialog), 150, 150).is_err());
    platform.request = patience;

    name_bus(&own, &active.address());
    done(conn.unmap_window(list));
    assert_eq!(look(&mut platform).0, only);
    let bus = String::from_utf8_lossy(&bus);
    if bus.is_empty() {
        done(conn.delete_property(own.root, atoms.AT_SPI_BUS));
    } else {
        name_bus(&own, &bus);
    }
    println!("RAN: an open list was owned by its window and had the keyboard");
}
