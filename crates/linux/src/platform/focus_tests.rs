//! Whose word counts when an element is to take the keyboard. For the
//! active window: Chromium 159 says it of its frame only while something
//! else listens on the accessibility bus, and the X server always knows.
//! For the keyboard: Chromium goes on saying that a page's field has it
//! while its address bar does. They are ignored by default;
//! `platform_tests` says how to run them and what they need.

use offhand_core::error::ErrorCode;
use offhand_core::platform::{ElementAction, ElementHandle, Platform, WindowHandle};
use x11rb::protocol::xproto::{ConnectionExt as _, Window as Id};

use super::LinuxPlatform;
use super::drop_down_tests::name_bus;
use crate::capture_tests::{done, listed, stay_connected};
use crate::keyboard_tests::browser;
use crate::platform_tests::{PATIENCE, platform, turn, wait_for, window_manager};
use crate::tree_tests::flat;
use crate::window_control_tests::{made, shown};
use crate::window_list;
use crate::x11::Desktop;

fn is_active(own: &Desktop, window: Id) -> Option<()> {
    wait_for(|| (window_list::active(own) == Ok(Some(window))).then_some(()))
}

/// Runs `then` on the active window, whose app is `browser` with `late`,
/// and on the password field of its page. The app never says that its
/// frame is the active one.
fn in_a_browser(
    test: &str,
    late: Option<u32>,
    then: impl FnOnce(&mut LinuxPlatform, &Desktop, WindowHandle, ElementHandle),
) {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let bus = own.property(own.root, own.atoms.AT_SPI_BUS, 1024);
    let bus = bus.expect("the property").expect("the root window").value;
    let _window_manager = window_manager(&mut platform);
    let window = made(&own, 0);
    let handle = WindowHandle(window.into());
    let taken = wait_for(|| {
        // openbox 3.6.1 may lose a request that comes while it starts.
        done(own.conn().map_window(window));
        let mut listed = platform.windows().ok()?.into_iter();
        listed.find(|one| one.handle == handle)
    });
    taken.expect("the window manager takes the window");
    listed(&mut platform, |one| one.handle == handle);
    is_active(&own, window).expect("a new window is the active one");
    let place = window_list::read(&own, window).expect("the window");
    let place = place.expect("it is there").0.bounds;
    let size = (place.width as i32, place.height as i32);

    let app = browser(test, (place.x, place.y, size.0, size.1), late);
    name_bus(&own, &app.address());
    let tree = platform.snapshot(handle).expect("the elements");
    let field = flat(&tree).into_iter().find(|one| one.state.password);
    let field = field.expect("the field of the page").handle;
    then(&mut platform, &own, handle, field);

    let bus = String::from_utf8_lossy(&bus);
    if bus.is_empty() {
        done(own.conn().delete_property(own.root, own.atoms.AT_SPI_BUS));
    } else {
        name_bus(&own, &bus);
    }
}

#[test]
#[ignore = "starts a window manager on the X display and opens windows of its own"]
fn a_field_takes_the_keyboard_in_the_window_the_x_server_calls_active() {
    in_a_browser("focus-page", Some(0), |platform, own, _, field| {
        let given = platform.act(field, &ElementAction::Focus);
        given.expect("the field takes the keyboard");

        let other = shown(own);
        is_active(own, other).expect("the newer window is the active one");
        let failed = platform.act(field, &ElementAction::Focus);
        let failed = failed.expect_err("it would take the keyboard from the other");
        assert_eq!(failed.code, ErrorCode::Unsupported);
    });
    println!("RAN: a field took the keyboard in the window the X server calls active");
}

#[test]
#[ignore = "starts a window manager on the X display and opens windows of its own"]
fn a_field_behind_the_address_bar_gets_the_keyboard_or_is_told_not_to_have_it() {
    // What `type` is judged by is the element that has it, and not the
    // password field that goes on saying so.
    let has = |platform: &mut LinuxPlatform, window| {
        let found = platform.focused(window).expect("the window is read");
        found.expect("an element has the keyboard").name
    };
    in_a_browser("focus-behind", Some(3), |platform, _, window, field| {
        assert_eq!(has(platform, window), "Address");
        let given = platform.act(field, &ElementAction::Focus);
        given.expect("the field takes the keyboard");
        assert_eq!(has(platform, window), "Password");
    });
    in_a_browser("focus-deaf", None, |platform, _, window, field| {
        let given = platform.act(field, &ElementAction::Focus);
        let failed = given.expect_err("the address bar has it still");
        assert_eq!(failed.code, ErrorCode::Refused);
        assert_eq!(has(platform, window), "Address");
    });
    println!("RAN: a field behind an address bar got the keyboard, or was told not to have it");
}
