//! The numbers drawn on a picture: whose, where and how they read.

use super::numbers::Numbered;
use super::{Bounds, Capabilities, Filter, Role, Screenshot, Snapshot};
use crate::config::Limits;
use crate::platform::{Captured, ElementHandle, RawElement, WindowHandle};

const GREY: u8 = 90;
const WHITE: [u8; 3] = [255; 3];

const fn bounds(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

/// A grey picture of `width` by `height` pixels that shows the screen from
/// (100, 50), two points to a pixel.
fn grey(width: u32, height: u32) -> Screenshot {
    let captured = Captured {
        bounds: bounds(100, 50, 2 * width, 2 * height),
        width,
        height,
        rgb: vec![GREY; (width * height * 3) as usize],
    };
    Screenshot::new(captured, 1568).unwrap()
}

/// The part of `shot` as text: `#` for the ink of a digit, `.` for a colour
/// and a space where nothing was drawn.
fn drawn(shot: &Screenshot, (left, top): (u32, u32), (width, height): (u32, u32)) -> Vec<String> {
    let row = |y: u32| {
        let dot = |x: u32| match shot.pixel(left + x, top + y) {
            WHITE => '#',
            [GREY, GREY, GREY] => ' ',
            _ => '.',
        };
        (0..width).map(dot).collect()
    };
    (0..height).map(row).collect()
}

#[test]
fn a_number_stands_beside_the_frame_of_its_element() {
    let one = Numbered {
        id: 17,
        // 60 to 80 across and 20 to 40 down, in pixels.
        bounds: bounds(100 + 120, 50 + 40, 40, 40),
    };
    let (shot, count) = grey(120, 60).with_numbers(&[one]);
    assert_eq!(count, 1);
    // 26 pixels wide and 18 high, to the left of the frame.
    let digits = [
        "..........................",
        "..........................",
        "......##......##########..",
        "......##......##########..",
        "....####..............##..",
        "....####..............##..",
        "......##............##....",
        "......##............##....",
        "......##..........##......",
        "......##..........##......",
        "......##........##........",
        "......##........##........",
        "......##........##........",
        "......##........##........",
        "....######......##........",
        "....######......##........",
        "..........................",
        "..........................",
    ];
    assert_eq!(drawn(&shot, (34, 20), (26, 18)), digits);
    let frame = drawn(&shot, (60, 20), (20, 20));
    assert_eq!(frame[0], ".".repeat(20));
    assert_eq!(frame[10], format!(".{}.", " ".repeat(18)));
    assert_eq!(frame[19], ".".repeat(20));
    // Nothing else of the picture changed.
    assert_eq!(drawn(&shot, (81, 0), (39, 60)), vec![" ".repeat(39); 60]);
    // The two share a colour, and the next number has another.
    let colour = |id| {
        let (shot, _) = grey(120, 60).with_numbers(&[Numbered { id, ..one }]);
        assert_eq!(shot.pixel(60, 20), shot.pixel(59, 20));
        shot.pixel(60, 20)
    };
    assert_ne!(colour(17), colour(18));
}

#[test]
fn numbers_keep_off_each_other_and_off_other_elements() {
    // A row of buttons with no room between them: the numbers go above.
    let row = |id: u32| Numbered {
        id,
        bounds: bounds(60 + 40 * i32::try_from(id).unwrap(), 50 + 80, 40, 40),
    };
    let (shot, count) = grey(120, 60).with_numbers(&[row(1), row(2), row(3)]);
    assert_eq!(count, 3);
    for id in 1..=3 {
        let above = drawn(&shot, (20 * (id - 1), 22), (14, 18));
        assert!(
            above.iter().any(|line| line.contains('#')),
            "{id}: {above:?}"
        );
        let inside = drawn(&shot, (20 * id - 19, 41), (18, 18));
        assert_eq!(inside, vec![" ".repeat(18); 18], "{id}");
    }
}

#[test]
fn a_number_stays_in_the_picture_and_an_element_outside_it_has_none() {
    let at = |id, x, y, width, height| Numbered {
        id,
        bounds: bounds(x, y, width, height),
    };
    let whole = at(1, 100, 50, 240, 120);
    let cut = at(2, 60, 20, 60, 60);
    let gone = at(3, 1000, 50, 20, 20);
    let empty = at(4, 150, 60, 0, 20);
    let (shot, count) = grey(120, 60).with_numbers(&[whole, cut, gone, empty]);
    assert_eq!(count, 2);
    assert_eq!((shot.width, shot.height), (120, 60));
    // Too small for a number: what fits is drawn, and nothing fails.
    let (small, count) = grey(6, 4).with_numbers(&[at(1234, 100, 50, 12, 8)]);
    assert_eq!((count, small.width, small.height), (1, 6, 4));
    // Asked for none, the picture is the one that was taken.
    assert_eq!(grey(120, 60).with_numbers(&[]), (grey(120, 60), 0));
}

#[test]
fn the_numbers_are_those_of_the_list_that_take_a_command() {
    let node = |id: u64, role, name: &str, press| {
        let mut node = RawElement::new(ElementHandle(id), role, name);
        node.bounds = Some(bounds(100, 50 + 20 * i32::try_from(id).unwrap(), 50, 20));
        node.capabilities = Capabilities {
            press,
            ..Capabilities::default()
        };
        node
    };
    let mut root = node(1, Role::Window, "Notes", true);
    let mut nowhere = node(5, Role::Button, "Hidden", true);
    nowhere.bounds = None;
    root.children = vec![
        node(2, Role::Button, "Save", true),
        node(3, Role::Text, "Saved", false),
        node(4, Role::MenuItem, "File", false),
        nowhere,
    ];
    // An open menu, which the list has first and the picture does not show.
    let menu = node(6, Role::MenuItem, "Copy", true);
    let snapshot = Snapshot::with_owned(WindowHandle(1), vec![(WindowHandle(2), menu)], root);
    let ids = |filter: &Filter| {
        let numbered = snapshot.numbered(filter, &Limits::default()).unwrap();
        numbered.iter().map(|one| one.id).collect::<Vec<_>>()
    };
    assert_eq!(ids(&Filter::default()), [3, 5]);
    let save = Filter {
        text: Some("save".to_owned()),
        ..Filter::default()
    };
    assert_eq!(ids(&save), [3]);
}
