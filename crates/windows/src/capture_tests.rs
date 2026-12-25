use std::time::Duration;

use offhand_core::error::ErrorCode;
use offhand_core::perception::Bounds;
use offhand_core::platform::Missed;

use crate::capture::{Turn, in_order, not_drawn, part, rgb};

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
fn a_window_that_was_not_drawn_fails_and_says_why() {
    let said = [
        (Missed::Late, "within 20 ms"),
        (Missed::Panicked, "a fault in offhand"),
        (Missed::Full(8), "8 windows"),
    ];
    for (missed, words) in said {
        let error = not_drawn(missed, Duration::from_millis(20));
        assert_eq!(error.code, ErrorCode::Io, "{missed:?}");
        assert!(error.message.contains(words), "{}", error.message);
    }
}

#[test]
fn a_picture_is_cut_to_the_part_of_the_window_that_shows() {
    // Four pixels across and three down; a pixel's red is its number.
    let pixels: Vec<u8> = (0..12).flat_map(|at| [0, 0, at, 0]).collect();
    let whole = Bounds {
        x: -10,
        y: 20,
        width: 4,
        height: 3,
    };
    let reds = |shows: Bounds| -> Vec<u8> {
        let rgb = part(&pixels, whole, shows);
        rgb.chunks_exact(3).map(|pixel| pixel[0]).collect()
    };
    assert_eq!(reds(whole), (0..12).collect::<Vec<u8>>());
    // One pixel of rim at the left, the right and the bottom.
    let shows = Bounds {
        x: -9,
        y: 20,
        width: 2,
        height: 2,
    };
    assert_eq!(reds(shows), [1, 2, 5, 6]);
}

#[test]
fn a_window_whose_drawing_has_not_ended_is_not_drawn_again() {
    // No other test draws windows with these numbers.
    let first = Turn::of(1_000_001).expect("nothing draws it");
    assert!(Turn::of(1_000_001).is_none());
    let other = Turn::of(1_000_002);
    assert!(other.is_some(), "another window is drawn meanwhile");
    drop(first);
    assert!(Turn::of(1_000_001).is_some(), "it ended");
}
