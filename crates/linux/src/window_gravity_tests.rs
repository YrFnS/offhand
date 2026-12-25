//! The numbers of a place, held to ICCCM's own rule for each gravity.

use crate::window_gravity::{Framed, framed};

/// `WM_NORMAL_HINTS`: eighteen numbers, the flags first and the gravity
/// last, which counts only with the flag PWinGravity (bit 9).
fn hints(flags: u32, gravity: u32) -> [u32; 18] {
    let mut hints = [0; 18];
    (hints[0], hints[17]) = (flags, gravity);
    hints
}

/// `_NET_FRAME_EXTENTS`: left, right, top, bottom.
const EXTENTS: [u32; 4] = [1, 3, 20, 6];

#[test]
fn the_frame_and_the_gravity_are_read_from_the_windows_own_properties() {
    let in_frame = Framed {
        gravity: 1,
        left: 1,
        right: 3,
        top: 20,
        bottom: 6,
    };
    assert_eq!(framed(&[], &EXTENTS), in_frame);
    assert_eq!(framed(&hints(1 << 9, 1), &EXTENTS), in_frame);
    // Gravity that the flags do not announce is not read, and one that
    // ICCCM does not have is none.
    assert_eq!(framed(&hints(1 << 8, 10), &EXTENTS), in_frame);
    for none in [0, 11, u32::MAX] {
        assert_eq!(framed(&hints(1 << 9, none), &EXTENTS), in_frame);
    }
    // A property cut short names no gravity.
    assert_eq!(framed(&[1 << 9], &EXTENTS), in_frame);
    for gravity in 1..=10 {
        let own = Framed {
            gravity,
            ..in_frame
        };
        assert_eq!(framed(&hints(1 << 9 | 1 << 4, gravity), &EXTENTS), own);
    }
    // A window manager that says nothing of its frame.
    let bare = framed(&[], &[]);
    assert_eq!((bare.gravity, bare.left, bare.bottom), (1, 0, 0));
    assert_eq!(framed(&[], &[7]).left, 7);
}

#[test]
fn a_place_is_that_of_the_point_the_gravity_names() {
    let (width, height) = (300, 200);
    for gravity in 1..=10_u32 {
        let framed = framed(&hints(1 << 9, gravity), &EXTENTS);
        let (x, y) = framed.place((150, 120));
        // What ICCCM has a window manager do with it: the point of the
        // window, asked at (x, y), and the same point of its frame are one.
        let third = |of: u32, size: i32| match of {
            0 => 0,
            1 => size / 2,
            _ => size,
        };
        let (row, column) = ((gravity - 1) / 3, (gravity - 1) % 3);
        let corner = match gravity {
            10 => (x, y),
            _ => (
                x + third(column, width) - third(column, width + 4) + 1,
                y + third(row, height) - third(row, height + 26) + 20,
            ),
        };
        assert_eq!(corner, (150, 120), "gravity {gravity}");
    }
}

#[test]
fn only_in_two_gravities_a_resize_leaves_the_corner() {
    let keeps = |gravity| framed(&hints(1 << 9, gravity), &EXTENTS).keeps_corner();
    let kept: Vec<u32> = (1..=10).filter(|&gravity| keeps(gravity)).collect();
    assert_eq!(kept, [1, 10]);
}
