use offhand_core::perception::Bounds;

use crate::point_shows::{Slot, on_screen, top_at};

const fn slot(id: u32, mapped: bool, x: i32, y: i32, width: u32, height: u32) -> Slot {
    Slot {
        id,
        mapped,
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
