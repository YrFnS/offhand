//! An overlay on a real X server: a click goes through it, no list has it,
//! and no picture does.

use offhand_core::perception::Bounds;
use offhand_core::platform::{CaptureTarget, Platform, WindowHandle};
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{ClipOrdering, ConnectionExt as _, Rectangle};

use crate::capture_tests::{GREEN, colours, done, stay_connected};
use crate::overlay::{self, Kind};
use crate::platform_tests::{PATIENCE, platform, turn};
use crate::point_shows;
use crate::stacking;
use crate::window_control_tests::{StandIn, shown};
use crate::x11::Desktop;

const PLACE: Bounds = Bounds {
    x: 90,
    y: 90,
    width: 60,
    height: 40,
};

#[test]
#[ignore = "makes windows of its own on an X display that has no window manager"]
fn an_overlay_takes_no_click_and_is_in_no_list_and_no_picture() {
    let _turn = turn();
    stay_connected();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let window = shown(&own);
    let _list = StandIn::list(&own, &[window]);
    let mut platform = platform();
    let listed = platform.windows().expect("a list of windows");
    let handle = WindowHandle(window.into());
    let bounds = listed.iter().find(|one| one.handle == handle);
    let bounds = bounds.expect("the window is listed").bounds;
    let place = Bounds {
        x: bounds.x + 5,
        y: bounds.y + 5,
        ..PLACE
    };
    let id = overlay::make(&own, Kind::View, place, 0x00ff_00ff).expect("an overlay");
    done(own.conn().map_window(id));
    assert_eq!(overlay::all(&own).expect("the overlays"), [(id, place)]);
    assert!(overlay::is_one(&own, id).expect("an answer"));
    assert!(!overlay::is_one(&own, window).expect("an answer"));
    // A click at a point under it goes to the window.
    let shows = point_shows::shows(&own, window, place.x + 3, place.y + 3);
    assert!(shows.expect("an answer"));
    assert_eq!(platform.windows().expect("a list").len(), listed.len());
    let all = u64::from(bounds.width) * u64::from(bounds.height);
    for target in [CaptureTarget::Window(handle), CaptureTarget::Display(1)] {
        let picture = platform.capture(target).expect("a picture");
        let counted = colours(&picture);
        assert_eq!(counted.get(&[0xff, 0, 0xff]), None, "{target:?}");
        assert_eq!(counted.get(&GREEN).copied(), usize::try_from(all).ok());
        let back = stacking::look(&own, id)
            .expect("a look")
            .expect("it is there");
        assert!(back.viewable, "it is back after the picture");
    }
    // Without the way through it is a window like any other.
    let whole = [Rectangle {
        x: 0,
        y: 0,
        width: 60,
        height: 40,
    }];
    let (set, input, any) = (SO::SET, SK::INPUT, ClipOrdering::UNSORTED);
    done(
        own.conn()
            .shape_rectangles(set, input, any, id, 0, 0, &whole),
    );
    assert!(!overlay::is_one(&own, id).expect("an answer"));
    let shows = point_shows::shows(&own, window, place.x + 3, place.y + 3);
    assert!(!shows.expect("an answer"), "it takes the click now");
}
