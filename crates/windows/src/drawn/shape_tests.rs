//! Where the labels of a drawing go, and how large its window is.

use offhand_core::config::Corner;
use offhand_core::perception::Bounds;
use offhand_core::platform::{At, Display};

use super::shape::{place, whole};

const fn at(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn a_label_stays_on_its_display() {
    let display = Display {
        number: 1,
        primary: true,
        bounds: at(-1000, 100, 1000, 800),
        scale_percent: 150,
    };
    let size = (200, 40);
    for (asked, x, y) in [
        (At::Corner(Corner::TopLeft), -982, 118),
        (At::Corner(Corner::TopRight), -218, 118),
        (At::Corner(Corner::BottomLeft), -982, 842),
        (At::Corner(Corner::BottomRight), -218, 842),
        (At::Point(-500, 300), -500, 300),
        (At::Point(-50, 890), -200, 860),
        (At::Point(-5000, 0), -1000, 100),
    ] {
        assert_eq!(place(asked, size, &display), at(x, y, 200, 40), "{asked:?}");
    }
    // One larger than the display begins where that begins.
    let large = place(At::Point(-10, 200), (5000, 40), &display);
    assert_eq!((large.x, large.y), (-1000, 200));
}

#[test]
fn the_window_holds_all_that_is_drawn_and_no_more() {
    assert_eq!(whole(&[]), None);
    let places = [at(-10, 5, 20, 5), at(100, -40, 1, 1)];
    assert_eq!(whole(&places), Some([-10, -40, 101, 10]));
}
