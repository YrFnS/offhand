//! What is drawn over a real X screen: where it is, that it takes no click
//! and is in no picture of offhand's, and that it goes.

use offhand_core::config::Corner;
use offhand_core::perception::Bounds;
use offhand_core::platform::{
    At, CaptureTarget, Captured, Colour, Drawing, Form, Label, Platform, frame,
};

use crate::capture;
use crate::capture_tests::{colours, stay_connected};
use crate::overlay;
use crate::platform_tests::{PATIENCE, platform, turn};
use crate::x11::Desktop;

const AROUND: Bounds = Bounds {
    x: 200,
    y: 150,
    width: 120,
    height: 60,
};

fn pixel(picture: &Captured, x: usize, y: usize) -> [u8; 3] {
    let at = (y * picture.width as usize + x) * 3;
    [picture.rgb[at], picture.rgb[at + 1], picture.rgb[at + 2]]
}

fn label(text: &str, at: At) -> Label {
    Label {
        text: text.to_owned(),
        colour: Colour::Blue,
        at,
    }
}

#[test]
#[ignore = "draws over the X display for a moment"]
fn a_frame_and_a_bar_are_drawn_and_are_in_no_picture() {
    let _turn = turn();
    stay_connected();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let screen = || capture::screen(&own).expect("the screen");
    let before = screen();
    let mut platform = platform();
    let drawing = Drawing {
        forms: vec![Form {
            colour: Colour::Orange,
            parts: frame(AROUND),
        }],
        // A name can hold any text.
        labels: vec![label(
            "says \u{645}\nand\u{202e}",
            At::Corner(Corner::TopRight),
        )],
    };
    // Twice: the second is in the place of the first.
    for _ in 0..2 {
        platform.draw(&drawing).expect("it is drawn");
        assert_eq!(overlay::all(&own).expect("the overlays").len(), 2);
        let top = overlay::all(&own).expect("the overlays");
        let top = top.iter().map(|(_, place)| place.y).min();
        assert_eq!(top, Some(12), "the bar stays in its corner");
    }
    let shown = screen();
    let orange = Colour::Orange.rgb();
    for (x, y) in [(197, 147), (322, 212), (198, 180), (260, 211)] {
        assert_eq!(pixel(&shown, x, y), orange, "{x},{y}");
    }
    // What is inside the frame shows as it was.
    for (x, y) in [(200, 150), (319, 209), (260, 180)] {
        assert_eq!(pixel(&shown, x, y), pixel(&before, x, y), "{x},{y}");
    }
    let bar = overlay::all(&own).expect("the overlays");
    let bar = bar.iter().map(|(_, place)| *place).max_by_key(|at| at.x);
    let bar = bar.expect("the bar");
    assert_eq!(
        bar.x.unsigned_abs() + bar.width,
        shown.width - 12,
        "{bar:?}"
    );
    let counted = colours(&shown);
    let all = usize::try_from(bar.width * bar.height).expect("a count");
    assert!(counted[&Colour::Blue.rgb()] > all / 2, "its ground");
    assert!(counted.contains_key(&[0xff, 0xff, 0xff]), "its text");
    let target = CaptureTarget::Display(1);
    let picture = platform.capture(target).expect("a picture");
    let counted = colours(&picture);
    assert_eq!(counted.get(&orange), None);
    assert_eq!(counted.get(&Colour::Blue.rgb()), None);
    // One at a point past the edge is moved onto the screen.
    let edge = Drawing {
        forms: Vec::new(),
        labels: vec![label("at the edge", At::Point(5000, 5000))],
    };
    platform.draw(&edge).expect("it is drawn");
    let [(_, place)] = overlay::all(&own).expect("the overlays")[..] else {
        panic!("one label");
    };
    let right = place.x.unsigned_abs() + place.width;
    let bottom = place.y.unsigned_abs() + place.height;
    assert_eq!((right, bottom), (shown.width, shown.height));
    platform
        .draw(&Drawing::default())
        .expect("it is taken away");
    assert!(overlay::all(&own).expect("the overlays").is_empty());
    assert_eq!(screen().rgb, before.rgb, "the screen is as it was");
}
