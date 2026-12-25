//! Which windows the watch window shows, where it sits and what it draws
//! where.

use offhand_core::config::{Corner, Watch};
use offhand_core::perception::Bounds;

use super::place::{self, Drawn, Found, Layout, Scene, layout, lines};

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
        process: 1,
        held: true,
        active: true,
        minimised: false,
        bounds: Some(bounds),
        inset: (0, 0),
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

/// One display of 2560 by 1440: the screen of the agent's own desktop.
const SCREEN: Bounds = bounds(0, 0, 2560, 1440);

/// What the watch window shows of `found` on that screen.
fn scene(found: Vec<Found>, running: usize) -> Scene {
    place::scene(found, running, SCREEN)
}

/// A window that is drawn whole.
const fn whole(window: usize, at: Bounds) -> Drawn {
    Drawn {
        window,
        part: at,
        cut: None,
    }
}

/// A window of a program offhand did not start: one the job does not hold.
fn stranger(window: usize, process: u32, app: &str, bounds: Bounds) -> Found {
    Found {
        process,
        held: false,
        ..found(window, app, bounds)
    }
}

#[test]
fn every_window_of_the_desktop_is_shown_back_to_front_whoever_started_its_program() {
    let list = bounds(86, 136, 321, 722);
    let main = bounds(22, 65, 477, 430);
    let other = bounds(600, 100, 300, 200);
    // From the front to the back, as Windows lists them.
    let seen = scene(
        vec![
            found(3, "charmap", list),
            found(1, "charmap", main),
            stranger(2, 77, "cmd", other),
        ],
        1,
    );
    // Not only the one a session is bound to, and not only those of the
    // programs offhand started: all three, the front last.
    let drawn = [whole(2, other), whole(1, main), whole(3, list)];
    assert_eq!(seen.windows, drawn);
    assert_eq!(seen.app.as_deref(), Some("charmap"));
    // A program nobody but another program started, alone and in front.
    let alone = scene(vec![stranger(2, 77, "cmd", other)], 0);
    assert_eq!(alone.windows, [whole(2, other)]);
    assert_eq!(lines(&alone)[0], "offhand: the agent's desktop: \"cmd\"");
}

#[test]
fn no_name_a_program_chooses_reads_as_offhands_own_words() {
    let title = "offhand: the agent's desktop";
    let front = |app: &str| {
        let [full, ..] = lines(&scene(vec![found(1, app, bounds(0, 0, 10, 10))], 1));
        full
    };
    // What offhand says of an empty desktop is not in quotes; a program
    // that names itself so is.
    let empty = format!("{title}: nothing is open");
    assert_eq!(lines(&Scene::default())[0], empty);
    assert_eq!(
        front("nothing is open"),
        format!("{title}: \"nothing is open\"")
    );
    assert_ne!(front("nothing is open"), empty);
    // A name that turns the line around, or hides in it, is written out.
    assert_eq!(
        front("a\u{202e}txt.exe"),
        format!("{title}: \"a\\u{{202e}}txt.exe\"")
    );
    assert_eq!(
        front("a\u{200b}b\nc"),
        format!("{title}: \"a\\u{{200b}}b\\u{{a}}c\"")
    );
    // And one cannot close the quotes to speak after them.
    let said = front("a\", 2 programs, no window to show");
    assert_eq!(said.matches('"').count(), 2, "{said}");
    assert!(said.ends_with("no window to show\""), "{said}");
}

#[test]
fn a_minimised_window_and_one_that_covers_no_pixel_are_left_out() {
    let main = bounds(22, 65, 477, 430);
    let minimised = Found {
        minimised: true,
        ..found(8, "charmap", bounds(-32000, -32000, 160, 28))
    };
    let empty = Found {
        bounds: None,
        ..found(7, "charmap", main)
    };
    let seen = scene(vec![minimised, found(1, "charmap", main), empty], 1);
    assert_eq!(seen.windows, [whole(1, main)]);
    assert_eq!(seen.app.as_deref(), Some("charmap"));
    // A desktop with nothing to show yet.
    assert_eq!(scene(Vec::new(), 0), Scene::default());
}

#[test]
fn a_desktop_with_programs_and_no_window_to_draw_never_reads_as_empty() {
    let title = "offhand: the agent's desktop";
    assert_eq!(
        lines(&scene(Vec::new(), 0))[0],
        format!("{title}: nothing is open")
    );
    // A program offhand started that has no window yet, or none at all.
    let one = scene(Vec::new(), 1);
    assert_eq!((one.windows.len(), one.programs), (0, 1));
    assert_eq!(
        lines(&one)[0],
        format!("{title}: 1 program, no window to show")
    );
    // Its only window minimised; and with it a program offhand did not
    // start, twice minimised: two programs, counted once each.
    let minimised = |found| Found {
        minimised: true,
        ..found
    };
    let at = bounds(-32000, -32000, 160, 28);
    let ours = minimised(found(1, "charmap", at));
    assert_eq!(scene(vec![ours.clone()], 1).programs, 1);
    let theirs = [5, 6].map(|window| minimised(stranger(window, 77, "cmd", at)));
    let both = scene(vec![ours, theirs[0].clone(), theirs[1].clone()], 1);
    assert_eq!((both.windows.len(), both.programs), (0, 2));
    assert_eq!(
        lines(&both)[0],
        format!("{title}: 2 programs, no window to show")
    );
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
    let seen = scene(vec![indicator.clone(), tip, found(1, "charmap", main)], 1);
    let tip = whole(4, bounds(480, 480, 120, 24));
    assert_eq!(seen.windows, [whole(1, main), tip]);
    // The program in front is one whose window can be.
    assert_eq!(seen.app.as_deref(), Some("charmap"));
    // One that shares only an edge touches; with nothing to touch, none is.
    let edge = never(5, bounds(499, 65, 10, 10));
    assert_eq!(scene(vec![edge, found(1, "", main)], 1).windows.len(), 2);
    let alone = scene(vec![indicator.clone()], 1);
    assert_eq!(
        (alone.windows.len(), alone.app, alone.programs),
        (0, None, 1)
    );
    // The same of a program offhand did not start: its indicator is left
    // out, and it is still a program that runs there.
    let theirs = Found {
        process: 77,
        held: false,
        ..indicator
    };
    let alone = scene(vec![theirs], 0);
    assert_eq!((alone.windows.len(), alone.programs), (0, 1));
}

#[test]
fn a_window_off_the_screen_is_counted_and_cannot_make_the_others_small() {
    let title = "offhand: the agent's desktop";
    let main = bounds(22, 65, 477, 430);
    // A second window a program put far away, in front.
    let far = bounds(30000, 30000, 300, 200);
    let seen = scene(vec![found(2, "far", far), found(1, "charmap", main)], 1);
    assert_eq!(
        (seen.windows.as_slice(), seen.outside),
        ([whole(1, main)].as_slice(), 1)
    );
    // The program in front is the one in front of what is drawn.
    assert_eq!(
        lines(&seen)[0],
        format!("{title}: 1 window off screen, \"charmap\"")
    );
    // The picture is as large as the window drawn, at the size it had alone.
    let parts: Vec<(usize, Bounds)> = seen.windows.iter().map(|w| (w.window, w.part)).collect();
    let laid = layout(&parts, WORK, 96, &watch(Corner::BottomRight, 360));
    assert_eq!(laid.parts, [(1, [0, 22, 360, 22 + 325])]);

    // Every window off it: nothing is drawn, and that is said, in numbers.
    let away = [
        found(2, "far", far),
        found(3, "far", bounds(-900, 0, 300, 200)),
    ];
    let none = scene(away.to_vec(), 1);
    assert_eq!(
        (none.windows.len(), none.app.as_deref(), none.outside),
        (0, None, 2)
    );
    assert_eq!(
        lines(&none)[0],
        format!("{title}: 1 program, 2 windows off screen")
    );
    // One that only touches the edge of the screen has no pixel on it.
    let beside = scene(vec![found(4, "far", bounds(2560, 0, 300, 200))], 1);
    assert_eq!((beside.windows.len(), beside.outside), (0, 1));
}

#[test]
fn of_a_window_partly_off_the_screen_the_part_on_it_is_drawn() {
    // Over the right and the bottom edge of a screen of 2560 by 1440.
    let over = bounds(2460, 1340, 477, 430);
    let seen = scene(vec![found(1, "charmap", over)], 1);
    // That part of the window, measured from the window's own corner.
    let drawn = Drawn {
        window: 1,
        part: bounds(2460, 1340, 100, 100),
        cut: Some([0, 0, 100, 100]),
    };
    assert_eq!(
        (seen.windows.as_slice(), seen.outside),
        ([drawn].as_slice(), 0)
    );
    // Over the left and the top edge.
    let over = bounds(-77, -30, 477, 430);
    let seen = scene(vec![found(1, "charmap", over)], 1);
    assert_eq!(seen.windows[0].part, bounds(0, 0, 400, 400));
    assert_eq!(seen.windows[0].cut, Some([77, 30, 477, 430]));
    // The corner Windows measures a window from is that of its unseen
    // border, 7 pixels to the left of what is drawn here.
    let bordered = Found {
        inset: (7, 0),
        ..found(1, "charmap", over)
    };
    let seen = scene(vec![bordered], 1);
    assert_eq!(seen.windows[0].cut, Some([84, 30, 484, 430]));
    // Larger than the screen on every side: the screen's worth of it.
    let huge = bounds(-10000, -10000, 40000, 40000);
    let seen = scene(vec![found(1, "huge", huge)], 1);
    assert_eq!(seen.windows[0].part, SCREEN);
    // A window wholly on the screen is drawn whole, border or none.
    let on_it = Found {
        inset: (7, 0),
        ..found(1, "charmap", bounds(22, 65, 477, 430))
    };
    assert_eq!(scene(vec![on_it], 1).windows[0].cut, None);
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
