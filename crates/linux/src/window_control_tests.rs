//! Windows of the test's own changed as a whole on a real X server, with no
//! window manager and with openbox. Ignored by default; `platform_tests`
//! says how to run them and what they need. The windows are made over a
//! connection of the test's own and go with it; what the test writes on
//! the root window to stand in for a window manager's list it takes back.

use std::process;

use offhand_core::actions::WindowChange;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::{Placed, Platform, WindowHandle, WindowState};
use x11rb::connection::Connection;
use x11rb::cookie::VoidCookie;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask, PropMode,
    Window as Id, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::LinuxPlatform;
use crate::capture_tests::{done, listed, stay_connected};
use crate::platform_tests::{PATIENCE, platform, required, turn, wait_for, window_manager};
use crate::window_request::Atoms;
use crate::x11::Desktop;

const MOVE: WindowChange = WindowChange::Move { x: 150, y: 120 };
const RESIZE: WindowChange = WindowChange::Resize {
    width: 320,
    height: 240,
};

/// A window of the test's own, 300x200 at 100,100, for a window manager to
/// manage, shown and naming this process. It goes when the connection
/// does.
fn shown(own: &Desktop) -> Id {
    let conn = own.conn();
    let window = conn.generate_id().expect("an id");
    let look = CreateWindowAux::new().background_pixel(0x0012_c456);
    let class = WindowClass::INPUT_OUTPUT;
    // Depth and visual 0: those of the root window.
    done(conn.create_window(0, window, own.root, 100, 100, 300, 200, 0, class, 0, &look));
    // The listing takes a window by the process it names.
    let (pid, number) = (own.atoms._NET_WM_PID, AtomEnum::CARDINAL);
    let process = [process::id()];
    done(conn.change_property32(PropMode::REPLACE, window, pid, number, &process));
    done(conn.map_window(window));
    window
}

/// The list of windows a window manager would publish, written by the
/// test on a display that has none, and taken back when the test ends.
struct StandIn<'a>(&'a Desktop);

impl<'a> StandIn<'a> {
    fn list(own: &'a Desktop, windows: &[Id]) -> Self {
        let (list, kind) = (own.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW);
        let conn = own.conn();
        done(conn.change_property32(PropMode::REPLACE, own.root, list, kind, windows));
        Self(own)
    }
}

impl Drop for StandIn<'_> {
    fn drop(&mut self) {
        let conn = self.0.conn();
        // Waited for: the connection goes right after, and a server drops
        // what a client that left had sent and not seen answered. The list
        // would stay, and the next test take the display for a managed one.
        let deleted = conn.delete_property(self.0.root, self.0.atoms._NET_CLIENT_LIST);
        _ = deleted.map(VoidCookie::check);
    }
}

fn change(platform: &mut LinuxPlatform, window: WindowHandle, to: WindowChange) -> Placed {
    let placed = platform.window(window, Some(to));
    let placed = placed.unwrap_or_else(|error| panic!("`window {to}` is asked: {error}"));
    assert!(placed.shows(to), "`window {to}` reads back as {placed:?}");
    placed
}

fn refused(answer: Result<Placed, Error>, to: WindowChange) -> Error {
    answer.expect_err(&format!("`window {to}` is refused"))
}

#[test]
#[ignore = "shows a window of its own on an X display that has no window manager"]
fn with_no_window_manager_a_window_is_moved_and_resized_and_nothing_else() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    if platform.windows().is_ok() {
        assert!(
            !required(),
            "the display lists windows, so a window manager may run"
        );
        println!("NOT VERIFIED: no window manager: the display lists its windows already");
        return;
    }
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

    platform.hand_to_another(handle);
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

/// Sends a client message of `kind` about `window` to the window manager.
fn tell(own: &Desktop, window: Id, kind: &[u8], data: [u32; 5]) {
    let conn = own.conn();
    let kind = conn.intern_atom(false, kind).expect("an atom").reply();
    let kind = kind.expect("the atom's number").atom;
    let event = ClientMessageEvent::new(32, window, kind, data);
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    done(conn.send_event(false, own.root, mask, event));
}

/// The first number of `property` of `window`.
fn number(own: &Desktop, window: Id, property: u32) -> Option<u32> {
    let read = own.property(window, property, 1).expect("a read")?;
    read.value32()?.next()
}

#[test]
#[ignore = "starts a window manager on the X display and changes two windows of its own"]
fn a_window_manager_moves_folds_and_fronts_a_window_and_no_workspace_is_switched() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    // Shown before the window manager starts, which takes on the windows
    // it finds (see `capture_own_tests`).
    let (first, second) = (shown(&own), shown(&own));
    let _window_manager = window_manager(&mut platform);
    let (one, other) = (WindowHandle(first.into()), WindowHandle(second.into()));
    listed(&mut platform, |window| window.handle == one);
    listed(&mut platform, |window| window.handle == other);

    let moved = change(&mut platform, one, MOVE);
    let resized = change(&mut platform, one, RESIZE);
    assert_eq!((resized.bounds.x, resized.bounds.y), (150, 120));
    let relisted = listed(&mut platform, |window| window.handle == one);
    assert_eq!(relisted.bounds, resized.bounds);
    println!(
        "RAN: moved to {},{} and resized to {}x{} through _NET_MOVERESIZE_WINDOW, the window's \
         own corner where it was asked",
        moved.bounds.x, moved.bounds.y, resized.bounds.width, resized.bounds.height
    );

    let full = change(&mut platform, one, WindowChange::Maximize);
    let back = change(&mut platform, one, WindowChange::Restore);
    println!(
        "RAN: maximized to {}x{} and restored to {}x{} at {},{}",
        full.bounds.width,
        full.bounds.height,
        back.bounds.width,
        back.bounds.height,
        back.bounds.x,
        back.bounds.y
    );
    for to in [MOVE, RESIZE] {
        let full = change(&mut platform, one, WindowChange::Maximize);
        let kept = platform
            .window(one, Some(to))
            .expect("a maximized window is read");
        assert_eq!(
            kept, full,
            "`window {to}` asks nothing of a maximized window"
        );
        change(&mut platform, one, WindowChange::Restore);
    }

    change(&mut platform, other, WindowChange::Front);
    let folded = change(&mut platform, one, WindowChange::Minimize);
    let shown_again = change(&mut platform, one, WindowChange::Restore);
    println!(
        "RAN: minimized (in front: {}) and restored through a map (in front: {})",
        folded.front, shown_again.front
    );
    change(&mut platform, one, WindowChange::Maximize);
    change(&mut platform, one, WindowChange::Minimize);
    let unfolded = change(&mut platform, one, WindowChange::Restore);
    assert_eq!(unfolded.state, WindowState::Normal);
    println!("RAN: a window minimized while maximized was restored to neither");

    change(&mut platform, other, WindowChange::Front);
    let fronted = change(&mut platform, one, WindowChange::Front);
    let behind = platform
        .window(other, None)
        .expect("the other window is read");
    assert!(fronted.front && !behind.front, "{fronted:?} {behind:?}");
    println!("RAN: `window front` through _NET_ACTIVE_WINDOW put the window in front");

    // The window goes to a second workspace while the person stays on the
    // first.
    change(&mut platform, other, WindowChange::Front);
    tell(&own, own.root, b"_NET_NUMBER_OF_DESKTOPS", [2, 0, 0, 0, 0]);
    tell(&own, first, b"_NET_WM_DESKTOP", [1, 2, 0, 0, 0]);
    let atoms = Atoms::new(own.conn())
        .expect("atoms")
        .reply()
        .expect("atoms");
    let elsewhere =
        wait_for(|| (number(&own, first, atoms._NET_WM_DESKTOP) == Some(1)).then_some(()));
    elsewhere.expect("the window manager put the window on the second workspace");
    let current = || number(&own, own.root, atoms._NET_CURRENT_DESKTOP);
    let before = current();
    let to = WindowChange::Front;
    let error = refused(platform.window(one, Some(to)), to);
    assert_eq!(error.code, ErrorCode::Refused, "{error:?}");
    assert!(error.message.contains("another workspace"), "{error:?}");
    assert_eq!(current(), before, "the person's workspace was switched");
    println!(
        "RAN: `window front` of a window on another workspace was refused and the workspace \
         stayed {before:?}: {}",
        error.message
    );
}
