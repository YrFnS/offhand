//! `Platform::pointer` on a real X server: it answers where an XTEST move
//! put the pointer, in screen coordinates, and keeps nothing. Ignored by
//! default; `platform_tests` says how to run it. It posts real input, so
//! it runs only where `OFFHAND_REQUIRE_DISPLAY` says the display is a
//! virtual one.

use offhand_core::platform::Platform;
use x11rb::protocol::xproto::MOTION_NOTIFY_EVENT;

use crate::input::fake;
use crate::platform_tests::{PATIENCE, platform, required, turn};
use crate::x11::Desktop;

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn the_pointer_is_where_a_move_of_another_client_put_it() {
    if !required() {
        println!(
            "NOT VERIFIED: the pointer's place: the test moves the pointer of the display \
             DISPLAY names; set OFFHAND_REQUIRE_DISPLAY on a virtual X server"
        );
        return;
    }
    let _turn = turn();
    let mut platform = platform();
    // A second connection moves it, so nothing the platform holds says
    // where it is.
    let other = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    for (x, y) in [(40, 30), (0, 0), (199, 7), (3, 120)] {
        fake(&other, MOTION_NOTIFY_EVENT, 0, x, y).expect("the pointer moves");
        let at = platform.pointer().expect("the platform says where it is");
        assert_eq!(at, (i32::from(x), i32::from(y)));
    }
}
