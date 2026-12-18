//! Which windows the watch window shows, where it sits and what it draws
//! where.

use offhand_core::config::{Corner, Watch};
use offhand_core::perception::Bounds;

use super::place::{Found, Layout, Scene, layout, scene};

const fn bounds(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

/// A display of 1920 by 1080 whose taskbar takes the bottom 40 pixels.
const WORK: Bounds = bounds(0, 0, 1920, 1040);

fn found(window: usize, app: &str, bounds: Bounds) -> Found {
    Found {
        window,
        held: true,
        active: true,
        minimised: false,
        bounds: Some(bounds),
        app: app.to_owned(),
    }
}

fn watch(corner: Corner, side_pixels: u32) -> Watch {
    Watch {
        corner,
        side_pixels,
        ..Watch::default()
    }
}

fn right(layout: &Layout) -> i64 {
    i64::from(layout.window.x) + i64::from(layout.window.width)
}

fn bottom(layout: &Layout) -> i64 {
    i64::from(layout.window.y) + i64::from(layout.window.height)
}

#[test]
fn every_window_of_a_program_offhand_started_is_shown_back_to_front() {
    let list = bounds(86, 136, 321, 722);
    let main = bounds(22, 65, 477, 430);
    let other = bounds(600, 100, 300, 200);
    // From the front to the back, as Windows lists them.
    let seen = scene(vec![
        found(3, "charmap", list),
        found(1, "charmap", main),
        found(2, "cmd", other),
    ]);
    // Not only the one a session is bound to: all three, the front last.
    assert_eq!(seen.windows, [(2, other), (1, main), (3, list)]);
    assert_eq!(seen.app.as_deref(), Some("charmap"));
}

#[test]
fn a_window_of_no_program_offhand_started_a_minimised_and_an_empty_one_are_left_out() {
    let main = bounds(22, 65, 477, 430);
    // What Windows puts on every desktop, in no job of offhand's.
    let indicator = Found {
        held: false,
        ..found(9, "", bounds(2462, 1342, 50, 50))
    };
    let minimised = Found {
        minimised: true,
        ..found(8, "charmap", bounds(-32000, -32000, 160, 28))
    };
    let empty = Found {
        bounds: None,
        ..found(7, "charmap", main)
    };
    let seen = scene(vec![indicator, minimised, found(1, "charmap", main), empty]);
    assert_eq!(seen.windows, [(1, main)]);
    assert_eq!(seen.app.as_deref(), Some("charmap"));
    // A desktop with nothing to show yet.
    assert_eq!(scene(Vec::new()), Scene::default());
}

#[test]
fn a_window_that_is_never_the_active_one_is_shown_only_where_it_touches_the_others() {
    let main = bounds(22, 65, 477, 430);
    let never = |window, at| Found {
        active: false,
        ..found(window, "charmap", at)
    };
    // The input indicator Windows draws in the corner of the display, in
    // the program's own process and in front of it; and a tip by a button.
    let indicator = never(9, bounds(2462, 1342, 50, 50));
    let tip = never(4, bounds(480, 480, 120, 24));
    let seen = scene(vec![indicator.clone(), tip, found(1, "charmap", main)]);
    assert_eq!(seen.windows, [(1, main), (4, bounds(480, 480, 120, 24))]);
    // The program in front is one whose window can be.
    assert_eq!(seen.app.as_deref(), Some("charmap"));
    // One that shares only an edge touches; with nothing to touch, none is.
    let edge = never(5, bounds(499, 65, 10, 10));
    assert_eq!(scene(vec![edge, found(1, "", main)]).windows.len(), 2);
    assert_eq!(scene(vec![indicator]), Scene::default());
}

#[test]
fn it_sits_in_the_corner_asked_for_a_margin_from_the_edges() {
    let windows = [(1, bounds(22, 65, 477, 430))];
    for (corner, x, y) in [
        (Corner::TopLeft, Some(16), Some(16)),
        (Corner::TopRight, None, Some(16)),
        (Corner::BottomLeft, Some(16), None),
        (Corner::BottomRight, None, None),
    ] {
        let laid = layout(&windows, WORK, 96, &watch(corner, 360));
        // Against the far edge, the margin is on the other side.
        assert_eq!(x.unwrap_or(laid.window.x), laid.window.x, "{corner:?}");
        assert_eq!(y.unwrap_or(laid.window.y), laid.window.y, "{corner:?}");
        assert_eq!(x.map_or(right(&laid), |_| 1920 - 16), 1920 - 16);
        assert_eq!(y.map_or(bottom(&laid), |_| 1040 - 16), 1040 - 16);
    }
    // A work area that does not start at 0,0: a taskbar on the left.
    let work = bounds(60, 0, 1860, 1080);
    let laid = layout(&windows, work, 96, &watch(Corner::TopLeft, 360));
    assert_eq!((laid.window.x, laid.window.y), (76, 16));
}

#[test]
fn its_longest_side_is_the_setting_and_the_picture_keeps_its_shape() {
    // Wider than tall: the width is the side.
    let wide = [(1, bounds(100, 100, 1200, 600))];
    let laid = layout(&wide, WORK, 96, &watch(Corner::BottomRight, 360));
    assert_eq!((laid.window.width, laid.window.height), (360, 22 + 180));
    assert_eq!(laid.caption, 22);
    assert_eq!(laid.parts, [(1, [0, 22, 360, 202])]);
    // Taller than wide: the height is, caption and all.
    let tall = [(1, bounds(0, 0, 400, 1352))];
    let laid = layout(&tall, WORK, 96, &watch(Corner::BottomRight, 360));
    assert_eq!(laid.window.height, 360);
    assert_eq!(laid.parts, [(1, [0, 22, 100, 360])]);
    // Its caption needs the whole width, whatever the picture's is.
    assert_eq!(laid.window.width, 360);
}

#[test]
fn a_small_window_is_drawn_as_large_as_life_and_no_larger() {
    let small = [(1, bounds(300, 300, 200, 100))];
    let laid = layout(&small, WORK, 96, &watch(Corner::BottomRight, 360));
    assert_eq!(laid.parts, [(1, [0, 22, 200, 122])]);
    assert_eq!((laid.window.width, laid.window.height), (360, 122));
}

#[test]
fn each_window_is_drawn_where_it_is_among_the_others() {
    // A window and the list it opened, which reaches below it.
    let windows = [
        (1, bounds(22, 65, 477, 430)),
        (3, bounds(86, 136, 321, 722)),
    ];
    let laid = layout(&windows, WORK, 96, &watch(Corner::BottomRight, 800));
    // The two fit in 477 by 793 at full size, under a caption of 22.
    let scale = 778.0 / 793.0;
    let at = |pixels: f64| (pixels * scale).round() as i32;
    assert_eq!(laid.parts[0], (1, [0, 22, at(477.0), 22 + at(430.0)]));
    let list = [at(64.0), 22 + at(71.0), at(385.0), 22 + at(793.0)];
    assert_eq!(laid.parts[1], (3, list));
    assert_eq!(laid.window.height, 800);
}

#[test]
fn a_display_of_another_scale_gets_a_window_larger_by_as_much() {
    let windows = [(1, bounds(0, 0, 2000, 1000))];
    // 150 percent: 144 dots to the inch.
    let work = bounds(0, 0, 2880, 1560);
    let laid = layout(&windows, work, 144, &watch(Corner::BottomRight, 360));
    assert_eq!(laid.caption, 33);
    assert_eq!((laid.window.width, laid.window.height), (540, 33 + 270));
    assert_eq!((right(&laid), bottom(&laid)), (2880 - 24, 1560 - 24));
    // 200 percent.
    let laid = layout(&windows, work, 192, &watch(Corner::TopLeft, 360));
    assert_eq!((laid.window.x, laid.window.y), (32, 32));
    assert_eq!((laid.window.width, laid.caption), (720, 44));
}

#[test]
fn a_display_smaller_than_the_window_asked_for_holds_it_to_its_own_size() {
    let windows = [(1, bounds(0, 0, 1000, 1000))];
    let work = bounds(0, 0, 300, 200);
    let laid = layout(&windows, work, 96, &watch(Corner::BottomRight, 4000));
    // 200 less a margin on each side, and the picture under the caption.
    assert_eq!(laid.window.height, 168);
    assert_eq!(laid.parts, [(1, [0, 22, 146, 168])]);
    assert!(laid.window.x >= 0 && laid.window.y >= 0);
    assert!(right(&laid) <= 300 && bottom(&laid) <= 200, "{laid:?}");
    // A display with no room for even the margins: one pixel, inside it.
    let none = bounds(10, 10, 20, 20);
    let laid = layout(&windows, none, 96, &watch(Corner::BottomRight, 360));
    assert_eq!((laid.window.width, laid.window.height), (1, 1));
    assert!(laid.window.x >= 10 && right(&laid) <= 30, "{laid:?}");
    assert!(laid.window.y >= 10 && bottom(&laid) <= 30, "{laid:?}");
}

#[test]
fn with_no_window_to_draw_it_is_its_caption_alone() {
    let laid = layout(&[], WORK, 96, &watch(Corner::BottomRight, 360));
    assert_eq!((laid.window.width, laid.window.height), (360, 22));
    assert_eq!((right(&laid), bottom(&laid)), (1904, 1024));
    assert!(laid.parts.is_empty());
}
