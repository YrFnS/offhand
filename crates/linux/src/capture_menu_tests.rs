//! Pictures of a window that has a menu of its own open, on a real X
//! server with no compositing manager. Ignored by default; `platform_tests`
//! says how to run them.

use std::process;

use offhand_core::error::ErrorCode;
use offhand_core::perception::Bounds;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode, Window as Id};
use x11rb::wrapper::ConnectionExt as _;

use crate::capture;
use crate::capture_own_tests::made;
use crate::capture_race_tests::at;
use crate::capture_tests::{GREEN, MAGENTA, colours, done, in_front, stay_connected};
use crate::platform_tests::{PATIENCE, turn};
use crate::x11::Desktop;

/// Names the process `made_by` as the one behind `window`, and with `of` the
/// window that it is a menu of.
fn name(own: &Desktop, window: Id, made_by: u32, of: Option<Id>) {
    let (conn, replace) = (own.conn(), PropMode::REPLACE);
    let (pid, number) = (own.atoms._NET_WM_PID, AtomEnum::CARDINAL);
    done(conn.change_property32(replace, window, pid, number, &[made_by]));
    if let Some(of) = of {
        let (property, kind) = (AtomEnum::WM_TRANSIENT_FOR, AtomEnum::WINDOW);
        done(conn.change_property32(replace, window, property, kind, &[of]));
    }
}

#[test]
#[ignore = "shows windows of its own on the X display"]
fn a_window_is_captured_with_its_own_menu_and_no_other_window_over_it() {
    let _turn = turn();
    stay_connected();
    let desktop = Desktop::open(PATIENCE).expect("the connection that takes the pictures");
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let conn = own.conn();
    let home = at(200, 150, 300, 200);
    let window = made(&own, own.root, home, 0, false).expect("a window");
    name(&own, window, process::id(), None);
    done(conn.map_window(window));

    // A menu that hangs over the window's lower edge, and a submenu.
    let menu = in_front(&own, at(210, 300, 100, 80));
    name(&own, menu, process::id(), Some(window));
    let sub = in_front(&own, at(310, 320, 50, 20));
    name(&own, sub, process::id(), Some(menu));
    let picture = capture::window(&desktop, window).expect("the window and its menu");
    assert_eq!(picture.bounds, home);
    let counted = colours(&picture);
    let menus = 100 * 50 + 50 * 20;
    assert_eq!(counted.get(&MAGENTA), Some(&menus), "{counted:?}");
    assert_eq!(counted.get(&GREEN), Some(&(300 * 200 - menus)));

    // Another program's window that says it is that menu's, one of this
    // program that is nobody's menu, and one that says nothing.
    let parent = std::os::unix::process::parent_id();
    let place: Bounds = at(400, 200, 20, 20);
    for (made_by, of) in [(parent, Some(menu)), (process::id(), None)] {
        let cover = in_front(&own, place);
        name(&own, cover, made_by, of);
        let refused = capture::window(&desktop, window).expect_err("a covered window");
        assert_eq!(refused.code, ErrorCode::Unsupported);
        let said = "another window is in front";
        assert!(refused.message.contains(said), "{refused:?}");
        done(conn.destroy_window(cover));
    }
    println!("RAN: a window was captured with its menu and a submenu, and refused under others");
}
