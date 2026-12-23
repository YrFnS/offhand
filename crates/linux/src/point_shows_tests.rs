use offhand_core::perception::Bounds;

use offhand_core::error::{Error, ErrorCode};

use crate::point_shows::{Slot, on_screen, place_of, top_at, top_from};

const fn slot(id: u32, mapped: bool, x: i32, y: i32, width: u32, height: u32) -> Slot {
    Slot {
        id,
        mapped,
        popup: false,
        place: Bounds {
            x,
            y,
            width,
            height,
        },
    }
}

#[test]
fn the_front_most_window_that_holds_the_point_is_the_one_that_shows() {
    let stack = [
        slot(1, true, 0, 0, 1280, 1024),
        slot(2, true, 100, 100, 400, 300),
        slot(3, true, 300, 200, 400, 300),
    ];
    assert_eq!(top_at(&stack, 150, 150), Some(2));
    assert_eq!(top_at(&stack, 350, 250), Some(3));
    assert_eq!(top_at(&stack, 10, 10), Some(1));
}

#[test]
fn a_window_that_is_not_mapped_covers_nothing_and_shows_nowhere() {
    let stack = [
        slot(2, true, 100, 100, 400, 300),
        slot(3, false, 0, 0, 1280, 1024),
    ];
    assert_eq!(top_at(&stack, 150, 150), Some(2));
    let only = [slot(3, false, 0, 0, 1280, 1024)];
    assert_eq!(top_at(&only, 150, 150), None);
}

#[test]
fn the_edges_of_a_window_with_its_border_are_in_it_and_the_pixel_past_is_not() {
    let stack = [slot(2, true, 100, 100, 400, 300)];
    assert_eq!(top_at(&stack, 100, 100), Some(2));
    assert_eq!(top_at(&stack, 499, 399), Some(2));
    assert_eq!(top_at(&stack, 500, 399), None);
    assert_eq!(top_at(&stack, 499, 400), None);
    assert_eq!(top_at(&stack, 99, 100), None);
    assert_eq!(top_at(&stack, 100, 99), None);
    // A window partly off the screen holds the points that are on it.
    let off = [slot(4, true, -50, -50, 100, 100)];
    assert_eq!(top_at(&off, 0, 0), Some(4));
    assert_eq!(top_at(&off, 60, 0), None);
}

#[test]
fn an_empty_stack_shows_nothing() {
    assert_eq!(top_at(&[], 0, 0), None);
}

#[test]
fn a_point_is_on_the_screen_from_its_first_pixel_to_its_last() {
    assert!(on_screen(640, 480, 0, 0));
    assert!(on_screen(640, 480, 639, 479));
    assert!(!on_screen(640, 480, 640, 0));
    assert!(!on_screen(640, 480, 0, 480));
    assert!(!on_screen(640, 480, -1, 10));
    assert!(!on_screen(640, 480, 10, -1));
}

#[test]
fn a_border_alone_over_the_point_covers_it_and_one_ending_a_pixel_short_does_not() {
    // Inner rectangle 100,100 to 199,199 with a border of 5: 95,95 to 204,204.
    let place = place_of((95, 95), (100, 100), 5);
    assert_eq!(place, at(95, 95, 110, 110));
    let stack = [Slot {
        id: 7,
        mapped: true,
        popup: false,
        place,
    }];
    // The border, with the inner rectangle clear of the point.
    assert_eq!(top_at(&stack, 97, 150), Some(7));
    assert_eq!(top_at(&stack, 150, 202), Some(7));
    assert_eq!(top_at(&stack, 204, 204), Some(7));
    // A pixel past the border.
    assert_eq!(top_at(&stack, 94, 150), None);
    assert_eq!(top_at(&stack, 150, 205), None);
    assert_eq!(top_at(&stack, 205, 204), None);
}

const fn at(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn the_top_level_is_the_child_of_the_root_the_window_is_in() {
    let parents = |at: u32| {
        Ok(Some(match at {
            30 => 20,
            20 => 1,
            _ => x11rb::NONE,
        }))
    };
    assert_eq!(top_from(1, 30, parents), Ok(20));
    assert_eq!(top_from(1, 20, parents), Ok(20));
}

#[test]
fn a_window_that_went_away_or_has_no_root_is_an_error_and_never_a_window() {
    // The window itself, or the one above it, is gone at the read.
    let stale = |code: Result<u32, Error>| assert_eq!(code.unwrap_err().code, ErrorCode::StaleRef);
    stale(top_from(1, 30, |_| Ok(None)));
    stale(top_from(1, 30, |at| {
        Ok(if at == 30 { Some(20) } else { None })
    }));
    // A line that ends at no root.
    stale(top_from(1, 30, |_| Ok(Some(x11rb::NONE))));
    // Any other error stays itself.
    let lost = Error::new(ErrorCode::Io, "the server stopped");
    assert_eq!(top_from(1, 30, |_| Err(lost.clone())), Err(lost));
}
