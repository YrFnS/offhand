//! Windows of the test's own changed as a whole on a real X server with no
//! window manager; `window_control_wm_tests` has the same with openbox.
//! Ignored by default; `platform_tests` says how to run them and what they
//! need. The windows are made over a connection of the test's own and go
//! with it; what the test writes on the root window to stand in for a
//! window manager's list it takes back.

use std::process;

use offhand_core::actions::WindowChange;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::{Placed, Platform, WindowHandle, WindowState};
use x11rb::connection::Connection;
use x11rb::cookie::VoidCookie;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, PropMode, Window as Id, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::LinuxPlatform;
use crate::capture_tests::{done, listed, stay_connected};
use crate::clipboard_tests::is_lent_and_given_back;
use crate::closes_tests::asked_only_as_it_takes;
use crate::ending_tests::{
    a_held_key_goes_up_when_offhand_is_told_to_end, holds_until_told_to_end,
};
use crate::platform_tests::{PATIENCE, platform, required, turn};
use crate::x11::Desktop;

pub(crate) const MOVE: WindowChange = WindowChange::Move { x: 150, y: 120 };
pub(crate) const RESIZE: WindowChange = WindowChange::Resize {
    width: 320,
    height: 240,
};

/// A window of the test's own, 300x200 inside a border `border` wide whose
/// corner is at 100,100, naming this process and not shown yet. It goes
/// when the connection does.
pub(crate) fn made(own: &Desktop, border: u16) -> Id {
    let conn = own.conn();
    let window = conn.generate_id().expect("an id");
    let look = CreateWindowAux::new().background_pixel(0x0012_c456);
    let class = WindowClass::INPUT_OUTPUT;
    // Depth and visual 0: those of the root window.
    done(conn.create_window(
        0, window, own.root, 100, 100, 300, 200, border, class, 0, &look,
    ));
    // The listing takes a window by the process it names.
    let (pid, number) = (own.atoms._NET_WM_PID, AtomEnum::CARDINAL);
    let process = [process::id()];
    done(conn.change_property32(PropMode::REPLACE, window, pid, number, &process));
    window
}

/// Such a window with no border, shown, for a window manager to manage.
pub(crate) fn shown(own: &Desktop) -> Id {
    let window = made(own, 0);
    done(own.conn().map_window(window));
    window
}

/// The lists of windows a window manager would publish, written by the
/// test on a display that has none, and taken back when the test ends.
pub(crate) struct StandIn<'a>(&'a Desktop);

impl<'a> StandIn<'a> {
    pub(crate) fn list(own: &'a Desktop, windows: &[Id]) -> Self {
        let stand_in = Self(own);
        stand_in.publish(own.atoms._NET_CLIENT_LIST, windows);
        stand_in
    }

    /// Writes `windows` as the list `list` of the root window.
    pub(crate) fn publish(&self, list: Atom, windows: &[Id]) {
        let (own, kind) = (self.0, AtomEnum::WINDOW);
        let conn = own.conn();
        done(conn.change_property32(PropMode::REPLACE, own.root, list, kind, windows));
    }
}

impl Drop for StandIn<'_> {
    fn drop(&mut self) {
        let conn = self.0.conn();
        // Waited for: the connection goes right after, and a server drops
        // what a client that left had sent and not seen answered. The list
        // would stay, and the next test take the display for a managed one.
        let atoms = self.0.atoms;
        for list in [atoms._NET_CLIENT_LIST, atoms._NET_CLIENT_LIST_STACKING] {
            let deleted = conn.delete_property(self.0.root, list);
            _ = deleted.map(VoidCookie::check);
        }
    }
}

/// A display with no window manager, which lists no windows. None, with a
/// line that says so, where one runs and the display need not be as CI's.
pub(crate) fn unmanaged() -> Option<LinuxPlatform> {
    let mut platform = platform();
    if platform.windows().is_ok() {
        assert!(
            !required(),
            "the display lists windows, so a window manager may run"
        );
        println!("NOT VERIFIED: no window manager: the display lists its windows already");
        return None;
    }
    Some(platform)
}

pub(crate) fn change(
    platform: &mut LinuxPlatform,
    window: WindowHandle,
    to: WindowChange,
) -> Placed {
    let placed = platform.window(window, Some(to));
    let placed = placed.unwrap_or_else(|error| panic!("`window {to}` is asked: {error}"));
    assert!(placed.shows(to), "`window {to}` reads back as {placed:?}");
    placed
}

pub(crate) fn refused(answer: Result<Placed, Error>, to: WindowChange) -> Error {
    answer.expect_err(&format!("`window {to}` is refused"))
}

#[test]
#[ignore = "shows a window of its own on an X display that has no window manager"]
fn with_no_window_manager_a_window_is_moved_and_resized_and_nothing_else() {
    holds_until_told_to_end();
    let _turn = turn();
    stay_connected();
    let Some(mut platform) = unmanaged() else {
        return;
    };
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let id = shown(&own);
    let _list = StandIn::list(&own, &[id]);
    let handle = WindowHandle(id.into());
    let window = listed(&mut platform, |window| window.handle == handle);

    let was = platform.window(handle, None).expect("the window is read");
    // In front as the listing says: a window manager that stopped leaves
    // `_NET_ACTIVE_WINDOW` behind, naming an id the server may give again.
    let normal = |bounds| Placed {
        state: WindowState::Normal,
        bounds,
        front: window.focused,
    };
    assert_eq!(was, normal(window.bounds));
    assert_eq!((was.bounds.x, was.bounds.y), (100, 100));

    let moved = change(&mut platform, handle, MOVE);
    let at = Bounds {
        x: 150,
        y: 120,
        ..window.bounds
    };
    assert_eq!(moved, normal(at));
    let resized = change(&mut platform, handle, RESIZE);
    let sized = Bounds {
        width: 320,
        height: 240,
        ..at
    };
    assert_eq!(resized, normal(sized));
    // Partly off the screen: the platform asks what core lets through.
    let off = WindowChange::Move { x: -30, y: 50 };
    assert_eq!((change(&mut platform, handle, off).bounds.x), -30);
    let relisted = listed(&mut platform, |window| window.handle == handle);
    assert_eq!((relisted.bounds.x, relisted.bounds.y), (-30, 50));
    println!(
        "RAN: with no window manager the window was moved to 150,120, resized to 320x240 and \
         moved to -30,50 through ConfigureWindow, and each read back so"
    );

    for to in [
        WindowChange::Front,
        WindowChange::Minimize,
        WindowChange::Maximize,
    ] {
        let error = refused(platform.window(handle, Some(to)), to);
        assert_eq!(error.code, ErrorCode::Unsupported, "{error:?}");
        assert!(error.message.contains("no window manager"), "{error:?}");
        println!(
            "RAN: `window {to}` with no window manager: {}",
            error.message
        );
    }
    let restored = platform.window(handle, Some(WindowChange::Restore));
    assert_eq!(
        restored.expect("a restore of a normal window").state,
        WindowState::Normal
    );
    println!("RAN: `window restore` of a window that is neither asks nothing and reads it back");

    asked_only_as_it_takes(&mut platform, &own, id);
    a_held_key_goes_up_when_offhand_is_told_to_end(concat!(
        "window_control_tests::",
        "with_no_window_manager_a_window_is_moved_and_resized_and_nothing_else"
    ));
    is_lent_and_given_back();

    platform.hand_to_another(handle);
    let stale = platform.close(handle).expect_err("another app has the id");
    assert_eq!(stale.code, ErrorCode::StaleRef);
    let stale = platform.window(handle, Some(MOVE));
    assert_eq!(refused(stale, MOVE).code, ErrorCode::StaleRef);
    platform.windows().expect("the stand-in list");
    done(own.conn().destroy_window(id));
    let gone = platform.window(handle, None);
    let gone = gone.expect_err("a destroyed window is not read");
    assert_eq!(gone.code, ErrorCode::StaleRef, "{gone:?}");
    println!(
        "RAN: a handle whose id went to a later process, or whose window is gone, is stale_ref"
    );
}

/// What the server says of where the border's corner of `window` is.
fn border_corner(own: &Desktop, window: Id) -> (i16, i16) {
    let asked = own.conn().get_geometry(window).expect("a request");
    let geometry = asked.reply().expect("the window's geometry");
    (geometry.x, geometry.y)
}

#[test]
#[ignore = "shows a window of its own on an X display that has no window manager"]
fn with_no_window_manager_a_bordered_window_goes_by_its_own_corner_and_only_as_far_as_x11_places() {
    let _turn = turn();
    stay_connected();
    let Some(mut platform) = unmanaged() else {
        return;
    };
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let id = made(&own, 7);
    done(own.conn().map_window(id));
    let _list = StandIn::list(&own, &[id]);
    let handle = WindowHandle(id.into());
    listed(&mut platform, |window| window.handle == handle);

    // `ConfigureWindow` places the border's corner; a line names the
    // window's own, 7 further in.
    let was = platform.window(handle, None).expect("the window is read");
    assert_eq!((was.bounds.x, was.bounds.y), (107, 107));
    assert_eq!((was.bounds.width, was.bounds.height), (300, 200));
    let moved = change(&mut platform, handle, MOVE);
    assert_eq!((moved.bounds.x, moved.bounds.y), (150, 120));
    assert_eq!(border_corner(&own, id), (143, 113));
    println!("RAN: a window in a border of 7 was moved by its own corner to 150,120");

    // Past what a place of the protocol holds, 16 bits: asked, the server
    // would keep the low 16 and put the window somewhere else.
    for (x, y) in [(40_000, 120), (150, -40_000), (32_775, 120)] {
        let to = WindowChange::Move { x, y };
        let error = refused(platform.window(handle, Some(to)), to);
        assert_eq!(error.code, ErrorCode::Unsupported, "{error:?}");
        assert!(error.message.contains("32,768"), "{error:?}");
        assert_eq!(
            border_corner(&own, id),
            (143, 113),
            "`window {to}` moved it"
        );
    }
    let still = platform.window(handle, None).expect("the window is read");
    assert_eq!(still, moved);
    println!("RAN: three moves further than X11 places a window were refused, and it stayed");
}
