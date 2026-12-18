use offhand_core::perception::Bounds;

use crate::stacking::overlap;

const fn at(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

/// The screen of the virtual X server the display tests run on.
const SCREEN: Bounds = at(0, 0, 1280, 1024);

#[test]
fn a_window_on_the_screen_is_shown_whole() {
    let window = at(440, 49, 400, 105);
    assert_eq!(overlap(window, SCREEN), Some(window));
    assert_eq!(overlap(SCREEN, window), Some(window));
    assert_eq!(overlap(SCREEN, SCREEN), Some(SCREEN));
}

#[test]
fn of_a_window_partly_off_the_screen_the_part_on_it_is_shown() {
    // Over the right and the bottom edge, as in the display test.
    let shown = overlap(at(1101, 920, 400, 105), SCREEN);
    assert_eq!(shown, Some(at(1101, 920, 179, 104)));
    // Over the left and the top edge.
    let shown = overlap(at(-30, -20, 400, 105), SCREEN);
    assert_eq!(shown, Some(at(0, 0, 370, 85)));
    // Wider than the screen.
    let shown = overlap(at(-100, 500, 2000, 100), SCREEN);
    assert_eq!(shown, Some(at(0, 500, 1280, 100)));
}

#[test]
fn a_window_off_the_screen_shows_nothing() {
    assert_eq!(overlap(at(1280, 0, 400, 105), SCREEN), None);
    assert_eq!(overlap(at(0, 1024, 400, 105), SCREEN), None);
    assert_eq!(overlap(at(-400, 0, 400, 105), SCREEN), None);
    assert_eq!(overlap(at(-25_000, -25_000, 400, 105), SCREEN), None);
    // The last pixel on the screen, and the first off it.
    let last = overlap(at(1279, 1023, 400, 105), SCREEN);
    assert_eq!(last, Some(at(1279, 1023, 1, 1)));
    let last = overlap(at(-399, 0, 400, 105), SCREEN);
    assert_eq!(last, Some(at(0, 0, 1, 105)));
    // A window of no size, and numbers at the end of their range.
    assert_eq!(overlap(at(10, 10, 0, 105), SCREEN), None);
    let far = at(i32::MAX, i32::MAX, u32::MAX, u32::MAX);
    assert_eq!(overlap(far, SCREEN), None);
    let all = at(i32::MIN, i32::MIN, u32::MAX, u32::MAX);
    assert_eq!(overlap(all, SCREEN), Some(SCREEN));
}

#[test]
fn a_display_is_its_rectangle_of_the_screen() {
    // Two displays side by side on one screen of 3200x1080.
    let screen = at(0, 0, 3200, 1080);
    let (left, right) = (at(0, 0, 1280, 1024), at(1280, 0, 1920, 1080));
    assert_eq!(overlap(left, screen), Some(left));
    assert_eq!(overlap(right, screen), Some(right));
    // One the server lists beyond the screen it has pixels for.
    assert_eq!(overlap(at(3200, 0, 1920, 1080), screen), None);
    let part = overlap(at(2560, 0, 1920, 1080), screen);
    assert_eq!(part, Some(at(2560, 0, 640, 1080)));
}

#[test]
fn a_window_in_front_covers_one_it_reaches_into() {
    let window = at(440, 49, 400, 105);
    // A corner of it, all of it, and a window inside it.
    assert!(overlap(at(460, 69, 200, 150), window).is_some());
    assert!(overlap(at(0, 0, 1280, 1024), window).is_some());
    assert!(overlap(at(500, 60, 10, 10), window).is_some());
    // Beside it, edge to edge, and far away.
    assert!(overlap(at(840, 49, 200, 150), window).is_none());
    assert!(overlap(at(440, 154, 400, 105), window).is_none());
    assert!(overlap(at(240, 49, 200, 105), window).is_none());
    assert!(overlap(at(0, 500, 100, 100), window).is_none());
}
