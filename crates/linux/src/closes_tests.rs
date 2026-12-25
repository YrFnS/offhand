//! A window asked to close on a real X server. `window_control_tests` runs
//! this on a window of its own.

use offhand_core::error::ErrorCode;
use offhand_core::platform::{Platform, WindowHandle};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode, Window as Id};
use x11rb::wrapper::ConnectionExt as _;

use crate::LinuxPlatform;
use crate::capture_tests::done;
use crate::platform_tests::wait_for;
use crate::x11::Desktop;

/// Holds that `id` of `own`, which takes no message to close, is asked for
/// none, and that it gets exactly that message once it does.
pub(crate) fn asked_only_as_it_takes(platform: &mut LinuxPlatform, own: &Desktop, id: Id) {
    let (conn, handle) = (own.conn(), WindowHandle(id.into()));
    let refused = platform.close(handle).expect_err("it takes no message");
    assert_eq!(refused.code, ErrorCode::Unsupported, "{refused:?}");

    let atom = |name: &[u8]| {
        let asked = conn.intern_atom(false, name).expect("a request");
        asked.reply().expect("the atom's number").atom
    };
    let [protocols, delete] = [&b"WM_PROTOCOLS"[..], b"WM_DELETE_WINDOW"].map(atom);
    let kind = AtomEnum::ATOM;
    done(conn.change_property32(PropMode::REPLACE, id, protocols, kind, &[delete]));
    platform.close(handle).expect("it is asked to close");
    let told = wait_for(|| {
        // Events are read with the answer to a request (`local`).
        conn.sync().expect("a round trip");
        let event = conn.poll_for_event().expect("the connection holds")?;
        let Event::ClientMessage(told) = event else {
            return None;
        };
        Some(told)
    });
    let told = told.expect("the message comes");
    assert_eq!((told.window, told.type_), (id, protocols));
    assert_eq!(told.data.as_data32()[0], delete);
    platform
        .window(handle, None)
        .expect("the app decides, and it stays");
    println!("RAN: WM_DELETE_WINDOW reached a window that takes it, and none that does not");
}
