//! A platform may leave the rim of a window out of its picture: Windows puts
//! a border that shows nothing around a window that can be resized. A pixel
//! is then counted from the part the picture shows.

use super::fixtures::{batch, tree};
use super::point_fixtures::{Desk, LEFT_DOWN, LEFT_UP, pictured, to, window_at};
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::{Bounds, Shown};

/// What the picture shows of a window of 1200 by 600 points whose rim is 7
/// points wide, with a pixel to each point.
const SHOWN: Shown = Shown {
    bounds: Bounds {
        x: -393,
        y: 0,
        width: 1186,
        height: 593,
    },
    width: 1186,
    height: 593,
};

fn rimmed() -> Desk {
    Desk {
        rim: 7,
        ..Desk::new()
    }
}

#[test]
fn a_pixel_is_counted_from_the_part_of_the_window_that_the_picture_shows() {
    let mut desk = rimmed();
    let (mut session, number) = pictured(Mode::Drive, &mut desk, SHOWN);
    let line = batch("click 5,5");
    let result = session.run(&mut desk, number, &line).unwrap();
    assert_eq!(result.stopped, None);
    assert_eq!(desk.fake.received(), [to(-388, 5), LEFT_DOWN, LEFT_UP]);

    // A window that moved takes its rim with it.
    let mut desk = rimmed();
    let (mut session, number) = pictured(Mode::Drive, &mut desk, SHOWN);
    desk.fake.set_window(window_at(100, 50, 1200, 600), tree());
    let result = session.run(&mut desk, number, &line).unwrap();
    assert_eq!(result.stopped, None);
    assert_eq!(desk.fake.received(), [to(112, 55), LEFT_DOWN, LEFT_UP]);
}

#[test]
fn a_window_that_shows_less_or_more_than_the_picture_did_makes_it_stale() {
    // One that was maximised has no rim any more, though it may be listed
    // with the same rectangle.
    for (rim, (width, height)) in [(0, (1200, 600)), (7, (1201, 600))] {
        let mut desk = rimmed();
        let (mut session, number) = pictured(Mode::Drive, &mut desk, SHOWN);
        desk.rim = rim;
        desk.fake
            .set_window(window_at(-400, 0, width, height), tree());
        let line = batch("click 5,5");
        let result = session.run(&mut desk, number, &line).unwrap();
        let stopped = result.stopped.expect("the picture is old").error;
        assert_eq!(stopped.code, ErrorCode::StaleRef, "{rim}");
        assert!(desk.fake.received().is_empty(), "{rim}");
    }
}
