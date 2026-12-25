use offhand_core::perception::Bounds;

use crate::frame::shared;

fn at(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn the_border_that_shows_nothing_is_left_out() {
    // Windows 11: 7 pixels at the left, the right and the bottom.
    let whole = at(93, 50, 814, 607);
    assert_eq!(shared(whole, at(100, 50, 800, 600)), at(100, 50, 800, 600));
    // A maximised window reaches past the display on every side.
    let whole = at(-8, -8, 1936, 1048);
    assert_eq!(shared(whole, at(0, 0, 1920, 1032)), at(0, 0, 1920, 1032));
}

#[test]
fn a_picture_shows_no_pixel_outside_the_window() {
    let whole = at(100, 50, 800, 600);
    // A frame that is said to be larger than the window.
    assert_eq!(shared(whole, at(99, 49, 802, 602)), whole);
    assert_eq!(shared(whole, at(90, 60, 100, 900)), at(100, 60, 90, 590));
    // The window moved away between the two questions.
    assert_eq!(shared(whole, at(900, 50, 800, 600)), whole);
    assert_eq!(shared(whole, at(5000, 5000, 800, 600)), whole);
}
