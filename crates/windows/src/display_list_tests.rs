use offhand_core::error::ErrorCode;
use offhand_core::perception::Bounds;

use crate::capture::in_order;
use crate::display_list::{numbered, percent};

fn display(x: i32, y: i32) -> Bounds {
    Bounds {
        x,
        y,
        width: 1920,
        height: 1080,
    }
}

#[test]
fn displays_are_numbered_from_one_in_the_order_a_capture_counts_them() {
    let found = vec![display(1920, 0), display(0, 0), display(-1920, 0)];
    // The display at the origin is the primary one, at 144 dots.
    let facts = |bounds: Bounds| Some((bounds.x == 0, if bounds.x == 0 { 144 } else { 96 }));
    let listed = numbered(found.clone(), facts).unwrap();

    let numbers: Vec<u32> = listed.iter().map(|display| display.number).collect();
    assert_eq!(numbers, [1, 2, 3]);
    // A capture of the number n shows the n-th rectangle of `in_order`.
    let places: Vec<Bounds> = listed.iter().map(|display| display.bounds).collect();
    assert_eq!(places, in_order(found));
    let primary: Vec<bool> = listed.iter().map(|display| display.primary).collect();
    assert_eq!(primary, [true, false, false]);
    let scales: Vec<u32> = listed.iter().map(|display| display.scale_percent).collect();
    assert_eq!(scales, [150, 100, 100]);
}

#[test]
fn a_display_windows_says_nothing_of_fails_the_listing_and_is_named() {
    let found = vec![display(0, 0), display(1920, 0)];
    let facts = |bounds: Bounds| (bounds.x == 0).then_some((true, 96));
    let error = numbered(found, facts).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
    assert!(error.message.contains("display 2"), "{}", error.message);
    assert!(numbered(Vec::new(), |_| None).unwrap().is_empty());
}

#[test]
fn ninety_six_dots_to_the_inch_is_a_hundred_percent() {
    let settings = [(96, 100), (120, 125), (144, 150), (168, 175), (192, 200)];
    for (dpi, scale) in settings {
        assert_eq!(percent(dpi), scale, "{dpi}");
    }
}

#[test]
fn dots_between_two_percents_round_to_the_nearer_one() {
    // 106 dots are 110.4 percent, and 97 are 101.04.
    assert_eq!(percent(106), 110);
    assert_eq!(percent(97), 101);
    assert_eq!(percent(480), 500);
}

#[test]
fn no_number_of_dots_overflows() {
    assert_eq!(percent(0), 0);
    assert_eq!(percent(u32::MAX), u32::MAX / 96);
}
