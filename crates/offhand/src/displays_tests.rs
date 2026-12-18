use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::Display;
use offhand_core::platform::fake::FakePlatform;
use serde_json::json;

use crate::displays::run;
use crate::test_desktop::{golden, is_clean, printed};

fn display(number: u32, (x, y): (i32, i32), (width, height): (u32, u32), scale: u32) -> Display {
    Display {
        number,
        bounds: Bounds {
            x,
            y,
            width,
            height,
        },
        scale_percent: scale,
        primary: number == 1,
    }
}

/// Three displays: the main one, one to its left, and one to its right
/// that starts higher up.
fn desktop() -> FakePlatform {
    let mut platform = FakePlatform::new();
    platform.set_displays(vec![
        display(1, (0, 0), (1920, 1080), 150),
        display(2, (-1280, 0), (1280, 1024), 100),
        display(3, (1920, -200), (2560, 1440), 125),
    ]);
    platform
}

#[test]
fn lists_the_displays_as_text() {
    let (text, _) = run(&mut desktop()).unwrap();
    assert_eq!(text, golden("displays.txt"));
    assert!(is_clean(&text, 3));
}

#[test]
fn lists_the_displays_as_json() {
    let (_, data) = run(&mut desktop()).unwrap();
    assert_eq!(printed("displays", data), golden("displays.json"));
}

#[test]
fn no_displays_is_an_empty_list() {
    let (text, data) = run(&mut FakePlatform::new()).unwrap();
    assert_eq!(text, "");
    assert_eq!(data, json!({ "displays": [] }));
}

#[test]
fn a_platform_failure_keeps_its_code() {
    let mut platform = desktop();
    platform.fail_next(Error::new(ErrorCode::Io, "no desktop"));
    let error = run(&mut platform).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
}
