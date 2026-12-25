//! Which windows are listed and in what order, on a real X server with no
//! window manager: what one would publish of the test's own windows the
//! test writes itself. Ignored by default; `platform_tests` says how to run
//! it.

use offhand_core::platform::Platform;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, PropMode, Window as Id};
use x11rb::wrapper::ConnectionExt as _;

use crate::LinuxPlatform;
use crate::capture_tests::{done, stay_connected};
use crate::platform_tests::{PATIENCE, turn};
use crate::window_control_tests::{StandIn, made, unmanaged};
use crate::x11::Desktop;

/// A window with this title, whose `_NET_WM_WINDOW_TYPE` names these types.
fn window(own: &Desktop, title: &str, types: &[Atom]) -> Id {
    let (id, conn, replace) = (made(own, 0), own.conn(), PropMode::REPLACE);
    let (name, text) = (AtomEnum::WM_NAME, AtomEnum::STRING);
    done(conn.change_property8(replace, id, name, text, title.as_bytes()));
    let kind = own.atoms._NET_WM_WINDOW_TYPE;
    done(conn.change_property32(replace, id, kind, AtomEnum::ATOM, types));
    id
}

fn titles(platform: &mut LinuxPlatform) -> Vec<String> {
    let windows = platform.windows().expect("the windows are listed");
    windows.into_iter().map(|window| window.title).collect()
}

#[test]
#[ignore = "makes windows of its own on an X display that has no window manager"]
fn windows_are_listed_front_to_back_without_the_panel_and_the_desktop_window() {
    let _turn = turn();
    stay_connected();
    let Some(mut platform) = unmanaged() else {
        return;
    };
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let atom = |name: &str| {
        let asked = own.conn().intern_atom(false, name.as_bytes());
        asked.expect("a request").reply().expect("an atom").atom
    };
    let normal = [atom("_NET_WM_WINDOW_TYPE_NORMAL")];
    let panel = window(&own, "panel", &[atom("_NET_WM_WINDOW_TYPE_DOCK")]);
    // A desktop's own type before the one that EWMH has for it.
    let desk = [atom("_OWN_TYPE"), atom("_NET_WM_WINDOW_TYPE_DESKTOP")];
    let desk = window(&own, "desktop", &desk);
    let back = window(&own, "back", &normal);
    let front = window(&own, "front", &normal);
    let middle = window(&own, "middle", &[]);

    // In the order they were shown, while nothing says how they are stacked.
    let list = StandIn::list(&own, &[panel, desk, back, front, middle]);
    assert_eq!(titles(&mut platform), ["back", "front", "middle"]);
    // From the one at the back to the one in front, as EWMH has it.
    let stacking = own.atoms._NET_CLIENT_LIST_STACKING;
    list.publish(stacking, &[desk, back, middle, front, panel]);
    assert_eq!(titles(&mut platform), ["front", "middle", "back"]);
    // One that the stacking order does not hold comes last.
    list.publish(stacking, &[desk, front, middle, panel]);
    assert_eq!(titles(&mut platform), ["middle", "front", "back"]);
    println!("RAN: three windows were listed front to back, without the panel and the desktop");
}
