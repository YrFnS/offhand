//! Changes of a window that a stand-in for a window manager takes none of,
//! or a part of, on a real X server that has none: the server hands it each
//! request to place a window, and it does what the test wants with that.
//! Ignored by default; `platform_tests` says how to run them.

use std::thread;
use std::time::{Duration, Instant};

use offhand_core::platform::{Platform, WindowHandle};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConfigureWindowAux, ConnectionExt as _, EventMask,
};

use crate::capture_tests::{done, listed, stay_connected};
use crate::platform_tests::{PATIENCE, turn};
use crate::window_control_tests::{RESIZE, StandIn, shown, unmanaged};
use crate::x11::Desktop;

/// Has the server hand each request to place a window to `manager`.
fn takes_over(manager: &Desktop) {
    let mask = ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_REDIRECT);
    let conn = manager.conn();
    done(conn.change_window_attributes(manager.root, &mask));
}

#[test]
#[ignore = "takes the place of the window manager on an X display that has none"]
fn a_change_that_is_taken_in_part_or_not_at_all_is_answered_before_the_time_is_up() {
    let _turn = turn();
    stay_connected();
    let Some(mut platform) = unmanaged() else {
        return;
    };
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let id = shown(&own);
    let _list = StandIn::list(&own, &[id]);
    let handle = WindowHandle(id.into());
    listed(&mut platform, |window| window.handle == handle);
    let manager = Desktop::open(PATIENCE).expect("a connection of the stand-in's own");
    takes_over(&manager);

    let asked = Instant::now();
    let none = platform.window(handle, Some(RESIZE));
    let took = asked.elapsed();
    let none = none.expect("the window is read back");
    assert_eq!((none.bounds.width, none.bounds.height), (300, 200));
    assert!(took < PATIENCE / 4, "answered after {took:?}");

    // The width, and that only a while after it was asked for, as a busy
    // app does.
    let stand_in = thread::spawn(move || {
        let conn = manager.conn();
        // The first request is the one that it let lie.
        _ = conn.wait_for_event().expect("the first request");
        let event = conn.wait_for_event().expect("the second request");
        let Event::ConfigureRequest(asked) = event else {
            panic!("the stand-in is handed the request, not {event:?}");
        };
        thread::sleep(Duration::from_millis(300));
        let half = ConfigureWindowAux::new().width(u32::from(asked.width));
        done(conn.configure_window(asked.window, &half));
        // Kept until the test ends: the server hands on what comes later too.
        manager
    });
    let part = platform.window(handle, Some(RESIZE));
    let _manager = stand_in.join().expect("the stand-in did its part");
    let part = part.expect("the window is read back");
    assert_eq!((part.bounds.width, part.bounds.height), (320, 200));
    println!("RAN: a change taken by nobody was answered after {took:?}, one taken in part too");
}
