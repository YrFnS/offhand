//! What is drawn over a real X screen: where it is, that it takes no click
//! and is in no picture of offhand's, and that it goes.

use offhand_core::actions::{ShapeKind, parse_batch};
use offhand_core::config::{Actions, Corner, Limits};
use offhand_core::modes::Mode;
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{
    At, CaptureTarget, Captured, Colour, Drawing, ElementHandle, Form, Label, Platform, RawElement,
    Window, WindowHandle, frame,
};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;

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

pub(crate) fn pixel(picture: &Captured, x: usize, y: usize) -> [u8; 3] {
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

/// What guide mode draws for a line of each kind of shape, each at a button of
/// its own in a scripted window: the drawing a session hands the platform.
fn guide_drawing() -> Drawing {
    let whole = Bounds {
        x: 0,
        y: 0,
        width: 1000,
        height: 700,
    };
    let handle = WindowHandle(1);
    let mut root = RawElement::new(ElementHandle(1), Role::Window, "Guide");
    root.bounds = Some(whole);
    let mut lines = String::new();
    for (kind, y) in ShapeKind::ALL.into_iter().zip((80..).step_by(140)) {
        let number = root.children.len() + 2;
        let mut button = RawElement::new(ElementHandle(number as u64), Role::Button, kind.word());
        button.bounds = Some(Bounds {
            x: 320,
            y,
            width: 120,
            height: 40,
        });
        root.children.push(button);
        let colour = Colour::ALL[number % Colour::ALL.len()].word();
        lines += &format!("{0} #{number} \"{0}\" {colour}\n", kind.word());
    }
    let mut fake = FakePlatform::new();
    let name = || "Guide".to_owned();
    let window = Window {
        handle,
        app: name(),
        title: name(),
        bounds: whole,
        focused: true,
    };
    fake.set_window(window, root);
    fake.set_covers(&[]);
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let (limits, actions) = (Limits::default(), Actions::default());
    let mut session = Session::new(handle, Mode::Guide, rules, limits, actions);
    let (number, _) = session.observe(&mut fake).expect("the window is read");
    let lines = parse_batch(&lines, ShapeKind::ALL.len()).expect("lines of the grammar");
    let ran = session.run(&mut fake, number, &lines);
    let ran = ran.expect("the batch runs");
    assert_eq!((ran.done, ran.stopped), (ShapeKind::ALL.len(), None));
    let drawn = fake.person().drawn().last().expect("a drawing");
    drawn.clone()
}

#[test]
#[ignore = "draws over the X display for a moment"]
fn every_shape_of_guide_mode_is_drawn_and_is_in_no_picture() {
    let _turn = turn();
    stay_connected();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let screen = || capture::screen(&own).expect("the screen");
    let before = screen();
    let mut platform = platform();
    let drawing = guide_drawing();
    // A note is its text alone, and every other kind a form with its text.
    let kinds = ShapeKind::ALL.len();
    assert_eq!(
        (drawing.forms.len(), drawing.labels.len()),
        (kinds - 1, kinds)
    );
    platform.draw(&drawing).expect("it is drawn");
    // Each is an overlay, which is a window that takes no click.
    let over = || overlay::all(&own).expect("the overlays").len();
    assert_eq!(over(), 2 * kinds - 1);
    let shown = screen();
    let at = |at: i32| usize::try_from(at).expect("a place on the screen");
    for form in &drawing.forms {
        for part in &form.parts {
            for x in part.x..part.x.saturating_add_unsigned(part.width) {
                for y in part.y..part.y.saturating_add_unsigned(part.height) {
                    let on = pixel(&shown, at(x), at(y));
                    assert_eq!(on, form.colour.rgb(), "{x},{y}");
                }
            }
        }
    }
    // The ground of each text begins at its point.
    for label in &drawing.labels {
        let At::Point(x, y) = label.at else {
            panic!("at a point: {label:?}");
        };
        let on = pixel(&shown, at(x) + 1, at(y) + 1);
        assert_eq!(on, label.colour.rgb(), "{label:?}");
    }
    let target = CaptureTarget::Display(1);
    let picture = platform.capture(target).expect("a picture");
    let counted = colours(&picture);
    for colour in Colour::ALL {
        assert_eq!(counted.get(&colour.rgb()), None, "{colour:?}");
    }
    assert_eq!(over(), 2 * kinds - 1, "all are back after the picture");
    platform
        .draw(&Drawing::default())
        .expect("it is taken away");
    assert_eq!(over(), 0);
    assert_eq!(screen().rgb, before.rgb, "the screen is as it was");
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
        brief: None,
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
        brief: None,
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
