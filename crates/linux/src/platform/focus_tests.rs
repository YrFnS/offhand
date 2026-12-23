//! Whose word counts for the active window when an element is to take the
//! keyboard: Chromium 159 says it of its frame only while something else
//! listens on the accessibility bus, and the X server always knows. It is
//! ignored by default; `platform_tests` says how to run it and what it
//! needs.

use std::process;

use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, WindowHandle};

use super::drop_down_tests::name_bus;
use crate::bus_tests::{Fake, back, member};
use crate::capture_tests::{done, listed, stay_connected};
use crate::platform_tests::{PATIENCE, platform, turn, wait_for, window_manager};
use crate::tree_tests::{ENTRY, SHOWN, Thing, says};
use crate::window_control_tests::shown;
use crate::window_list;
use crate::x11::Desktop;

/// An app of this process with one frame, which is at `place` and does not
/// say that it is active, and a field in it.
fn page(place: (i32, i32, i32, i32)) -> Fake {
    let thing = |path, role, states, children| Thing {
        path,
        role,
        states,
        children,
        offers: &["Action", "Component", "Text"],
        extents: place,
        ..Thing::default()
    };
    let things = [
        thing("/root", 75, SHOWN, &["/frame"]),
        thing("/frame", 23, SHOWN, &["/field"]),
        thing("/field", 79, ENTRY, &[]),
    ];
    Fake::start("focus-page", move |call| match member(call).as_str() {
        "GetConnectionUnixProcessID" => back(call, &process::id()),
        "GrabFocus" => back(call, &true),
        _ => says(&things, call),
    })
}

#[test]
#[ignore = "starts a window manager on the X display and opens windows of its own"]
fn a_field_takes_the_keyboard_in_the_window_the_x_server_calls_active() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let bus = own.property(own.root, own.atoms.AT_SPI_BUS, 1024);
    let bus = bus.expect("the property").expect("the root window").value;
    let _window_manager = window_manager(&mut platform);
    let window = shown(&own);
    let handle = WindowHandle(window.into());
    listed(&mut platform, |one| one.handle == handle);
    let is_active = |id| wait_for(|| (window_list::active(&own) == Ok(Some(id))).then_some(()));
    is_active(window).expect("a new window is the active one");
    let place = window_list::read(&own, window).expect("the window");
    let place = place.expect("it is there").0.bounds;
    let size = (place.width as i32, place.height as i32);

    let app = page((place.x, place.y, size.0, size.1));
    name_bus(&own, &app.address());
    let tree = platform.snapshot(handle).expect("the elements");
    let field = &tree.children[0];
    assert_eq!(field.role, Role::TextField);
    let focus =
        |platform: &mut crate::LinuxPlatform| platform.act(field.handle, &ElementAction::Focus);
    focus(&mut platform).expect("the field takes the keyboard");

    let other = shown(&own);
    is_active(other).expect("the newer window is the active one");
    let failed = focus(&mut platform).expect_err("it would take the keyboard from the other");
    assert_eq!(failed.code, ErrorCode::Unsupported);

    let bus = String::from_utf8_lossy(&bus);
    if bus.is_empty() {
        done(x11rb::protocol::xproto::ConnectionExt::delete_property(
            own.conn(),
            own.root,
            own.atoms.AT_SPI_BUS,
        ));
    } else {
        name_bus(&own, &bus);
    }
    println!("RAN: a field took the keyboard in the window the X server calls active");
}
