//! Pictures of a window while the test stands in for a compositing
//! manager, on a real X server. Ignored by default; `platform_tests` says
//! how to run them. They need the X server alone.
//!
//! The test owns the selection a compositing manager owns, and redirects
//! its own window as one would, over a connection of its own: what it
//! owns and redirects goes with that connection. The overlay window of
//! Composite is not asked for.

use offhand_core::error::ErrorCode;
use offhand_core::platform::Captured;
use x11rb::CURRENT_TIME;
use x11rb::connection::Connection;
use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
use x11rb::protocol::xproto::{
    Atom, ConnectionExt as _, CreateWindowAux, Window as Id, WindowClass,
};

use crate::capture;
use crate::capture_own_tests::made;
use crate::capture_race_tests::at;
use crate::capture_tests::{GREEN, colours, done, in_front, stay_connected};
use crate::platform_tests::{PATIENCE, required, turn};
use crate::x11::Desktop;

/// The selection a compositing manager of the screen of `own` owns.
fn selection(own: &Desktop) -> Atom {
    let conn = own.conn();
    let mut screens = conn.setup().roots.iter();
    let screen = screens.position(|screen| screen.root == own.root);
    let name = format!(
        "_NET_WM_CM_S{}",
        screen.expect("the screen of the root window")
    );
    let asked = conn.intern_atom(false, name.as_bytes());
    asked.expect("a request").reply().expect("the name").atom
}

/// Makes `owner` the owner of `selection`; `x11rb::NONE` lets it go.
fn own_selection(own: &Desktop, selection: Atom, owner: Id) {
    done(
        own.conn()
            .set_selection_owner(owner, selection, CURRENT_TIME),
    );
    let asked = own.conn().get_selection_owner(selection);
    let now = asked.expect("a request").reply().expect("the owner").owner;
    assert_eq!(now, owner, "the selection has the owner it was given");
}

/// Holds `taken` to be a picture of the window's own colour alone.
fn solid(taken: Result<Captured, offhand_core::error::Error>, what: &str) {
    let picture = taken.unwrap_or_else(|error| panic!("{what}: {error:?}"));
    let all = (picture.width * picture.height) as usize;
    let counted = colours(&picture);
    assert_eq!(counted.get(&GREEN), Some(&all), "{what}: {counted:?}");
}

#[test]
#[ignore = "shows windows of its own on the X display and owns the compositing manager's selection"]
fn under_a_compositing_manager_only_a_window_the_server_keeps_is_captured() {
    let _turn = turn();
    stay_connected();
    let desktop = Desktop::open(PATIENCE).expect("the connection that takes the pictures");
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let conn = own.conn();
    let window = made(&own, own.root, at(200, 150, 300, 200), 0, false).expect("a window");
    done(conn.map_window(window));
    solid(capture::window(&desktop, window), "no compositing manager");

    // A window that is never shown, to own the selection with.
    let manager = conn.generate_id().expect("an id");
    let none = CreateWindowAux::new();
    let class = WindowClass::INPUT_ONLY;
    done(conn.create_window(0, manager, own.root, 0, 0, 1, 1, 0, class, 0, &none));
    let selection = selection(&own);
    own_selection(&own, selection, manager);
    let refused = capture::window(&desktop, window);
    let refused = refused.expect_err("the screen is not read under a compositing manager");
    assert_eq!(refused.code, ErrorCode::Unsupported, "{refused:?}");
    let said = "a compositing manager draws this screen";
    assert!(refused.message.contains(said), "{refused:?}");
    println!(
        "RAN: under a compositing manager, not redirected: {}",
        refused.message
    );

    let redirected = conn.composite_redirect_window(window, Redirect::AUTOMATIC);
    if redirected
        .ok()
        .and_then(|asked| asked.check().ok())
        .is_none()
    {
        assert!(!required(), "this X server redirects no window");
        println!("NOT VERIFIED: a redirected window: this X server has no Composite extension");
        return;
    }
    solid(capture::window(&desktop, window), "redirected");
    let cover = in_front(&own, at(250, 180, 200, 150));
    solid(capture::window(&desktop, window), "redirected and covered");
    println!("RAN: under a compositing manager, redirected: its own pixels, also covered");
    done(conn.destroy_window(cover));
    done(conn.composite_unredirect_window(window, Redirect::AUTOMATIC));

    own_selection(&own, selection, x11rb::NONE);
    solid(
        capture::window(&desktop, window),
        "the compositing manager gone",
    );
    println!("RAN: once nobody owns the selection, the screen is read again");
}
