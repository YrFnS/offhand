//! What the watch window shows and where it goes, with no server.

use offhand_core::config::Corner;
use offhand_core::perception::Bounds;
use offhand_core::platform::Captured;

use super::place::{Placing, small};

const fn at(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

fn picture(width: u32, height: u32, rgb: Vec<u8>) -> Captured {
    Captured {
        bounds: at(0, 0, width, height),
        width,
        height,
        rgb,
    }
}

#[test]
fn a_picture_is_made_smaller_by_the_middle_of_its_colours() {
    let grey = |values: &[u8]| {
        values
            .iter()
            .flat_map(|v| [*v, *v, *v])
            .collect::<Vec<u8>>()
    };
    let whole = picture(4, 2, grey(&[0, 10, 100, 100, 20, 30, 100, 100]));
    let half = small(&whole, 2);
    assert_eq!((half.width, half.height), (2, 1));
    assert_eq!(half.rgb, grey(&[15, 100]));
    let same = small(&whole, 400);
    assert_eq!((same.width, same.height, &same.rgb), (4, 2, &whole.rgb));
    // A side is never nothing.
    let flat = small(&picture(300, 1, vec![7; 900]), 30);
    assert_eq!((flat.width, flat.height), (30, 1));
    assert!(flat.rgb.iter().all(|value| *value == 7));
}

#[test]
fn it_sits_in_the_corner_named_on_the_display_named() {
    let display = at(1000, 0, 800, 600);
    for (corner, place) in [
        (Corner::TopLeft, (1012, 12)),
        (Corner::TopRight, (1588, 12)),
        (Corner::BottomLeft, (1012, 438)),
        (Corner::BottomRight, (1588, 438)),
    ] {
        let mut placing = Placing::default();
        placing.place(display, (200, 150), corner, &[]);
        let now = placing.now();
        assert_eq!((now.x, now.y), place, "{corner:?}");
        assert!(!placing.moves(display, (200, 150), corner));
        assert!(placing.moves(display, (200, 160), corner));
    }
}

#[test]
fn it_goes_beside_the_others_and_stays_once_it_has_a_place() {
    let (display, size) = (at(0, 0, 800, 600), (200, 150));
    let corner = Corner::BottomRight;
    let mut first = Placing::default();
    first.place(display, size, corner, &[]);
    let mut second = Placing::default();
    second.place(display, size, corner, &[first.now()]);
    assert_eq!(second.now(), at(588, 276, 200, 150));
    // The other has gone: nothing jumps.
    second.place(display, size, corner, &[]);
    assert_eq!(second.now(), at(588, 276, 200, 150));
    // With no place left it lies over another.
    let mut third = Placing::default();
    third.place(display, size, corner, &[display]);
    assert_eq!(third.now(), first.now());
    // One larger than the display is still somewhere.
    let mut large = Placing::default();
    large.place(display, (900, 700), Corner::TopLeft, &[]);
    assert_eq!(large.now(), at(12, 12, 900, 700));
}
