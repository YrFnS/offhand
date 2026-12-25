//! The watch window on a display that stands for the person's, with the
//! agent's desktop on a server of its own.

use offhand_core::config::{Corner, Watch};
use offhand_core::error::ErrorCode;
use offhand_core::platform::{CaptureTarget, Platform};
use x11rb::protocol::xproto::ConnectionExt as _;

use super::live_app::{Desk, soon};
use super::live_tests::opened;
use crate::capture;
use crate::capture_tests::{GREEN, colours, done, stay_connected};
use crate::overlay;
use crate::platform_tests::{PATIENCE, platform, turn};
use crate::x11::Desktop;

#[test]
#[ignore = "shows a window of its own on the X display"]
fn the_person_is_shown_what_the_agent_does_and_nothing_takes_the_view_away() {
    let _turn = turn();
    stay_connected();
    let persons = Desktop::open(PATIENCE).expect("the person's display");
    let mut desk = Desk::new("own-view");
    assert!(!desk.platform.shown_to_person(), "nothing shows it yet");
    let watch = Watch {
        corner: Corner::TopLeft,
        refresh_millis: 300,
        ..Watch::default()
    };
    desk.platform.show_to_person(&watch).expect("it is shown");
    assert!(desk.platform.shown_to_person());
    let views = overlay::all(&persons).expect("the overlays");
    let [(id, place)] = views[..] else {
        panic!("one watch window: {views:?}");
    };
    assert_eq!((place.x, place.y, place.width), (12, 12, 360));
    let green = || {
        let screen = capture::screen(&persons).expect("the person's screen");
        colours(&screen).get(&GREEN).copied().unwrap_or(0)
    };
    assert_eq!(green(), 0);
    // The app is 300 by 200 on a screen 800 wide, shown 360 wide.
    opened(&mut desk);
    assert!(soon(|| green() > 11_000), "the app shows: {}", green());
    // It is in no picture of offhand's.
    let mut other = platform();
    let picture = other.capture(CaptureTarget::Display(1)).expect("a picture");
    assert_eq!(colours(&picture).get(&GREEN), None);
    assert!(
        desk.platform.shown_to_person(),
        "a picture takes it for a moment"
    );
    // Another program hides it, each time it comes back: that is told.
    assert!(soon(|| {
        done(persons.conn().unmap_window(id));
        !desk.platform.shown_to_person()
    }));
    // Left alone it comes back.
    assert!(soon(|| desk.platform.shown_to_person()));
    // It ends with the platform.
    drop(desk);
    assert!(overlay::all(&persons).expect("the overlays").is_empty());
}

#[test]
#[ignore = "shows a window of its own on the X display"]
fn a_platform_on_the_persons_desktop_shows_nobody_anything() {
    let _turn = turn();
    let mut persons = platform();
    let refused = persons.show_to_person(&Watch::default()).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(!persons.shown_to_person());
}
