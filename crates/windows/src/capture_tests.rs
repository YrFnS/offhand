use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::perception::Bounds;

use crate::capture::{in_order, rgb, within};

fn display(x: i32, y: i32) -> Bounds {
    Bounds {
        x,
        y,
        width: 1920,
        height: 1080,
    }
}

#[test]
fn the_main_display_is_first_and_the_others_run_left_to_right() {
    let (main, left, right) = (display(0, 0), display(-1920, 0), display(1920, -200));
    let (above, below) = (display(-1920, -1080), display(1920, 900));
    let listed = vec![below, right, main, left, above];
    assert_eq!(in_order(listed), [main, above, left, right, below]);
    assert_eq!(in_order(vec![main]), [main]);
    assert!(in_order(Vec::new()).is_empty());
}

#[test]
fn the_main_display_is_the_one_that_holds_the_origin() {
    // A display that ends at the origin does not hold it.
    let (ends_there, main) = (display(-1920, -1080), display(0, 0));
    assert_eq!(in_order(vec![ends_there, main]), [main, ends_there]);
}

#[test]
fn pixels_lose_their_fourth_byte_and_swap_blue_with_red() {
    // Blue, green, red and a fourth byte, twice.
    let pixels = [1, 2, 3, 0, 40, 50, 60, 255];
    assert_eq!(rgb(&pixels), [3, 2, 1, 60, 50, 40]);
    assert!(rgb(&[]).is_empty());
}

#[test]
fn work_that_takes_too_long_is_not_waited_for() {
    assert_eq!(within(Duration::from_secs(30), || 7), Some(7));

    // As a window whose app is hung, which never draws it.
    let started = Instant::now();
    let hung = within(Duration::from_millis(20), || sleep(Duration::from_secs(3)));
    assert_eq!(hung, None);
    assert!(started.elapsed() < Duration::from_secs(2));
}
