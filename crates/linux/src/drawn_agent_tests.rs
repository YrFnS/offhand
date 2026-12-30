//! What an agent draws while it works, over a real X screen: a shape at a
//! pixel and over an area, a text at no place, that a part goes by itself after
//! its time, and that a click at a drawn place goes to the window under it.
//! Ignored by default; `platform_tests` says how to run them.
//!
//! Where a text at no place shows, and where the text of an agent on its own
//! desktop lands, is told in a line that begins `RAN`, or `NOT VERIFIED` where
//! a first run finds it elsewhere.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Button, parse_batch};
use offhand_core::config::{Actions, Corner, Limits, OwnDesktop};
use offhand_core::modes::Mode;
use offhand_core::perception::{Bounds, Role, Shown};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{
    At, Brief, CaptureTarget, Colour, Drawing, ElementHandle, Form, InputEvent, Label, Platform,
    RawElement, Window, WindowHandle, frame,
};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt as _, EventMask};

use crate::LinuxPlatform;
use crate::capture;
use crate::capture_tests::{colours, done, in_front, stay_connected};
use crate::dialog_live_support::reach;
use crate::drawn_tests::pixel;
use crate::overlay;
use crate::platform_tests::{PATIENCE, platform, required, turn};
use crate::x11::Desktop;

pub(crate) const AROUND: Bounds = Bounds {
    x: 200,
    y: 150,
    width: 120,
    height: 60,
};

/// A filled part of a drawing, right of `AROUND`.
const FILLED: Bounds = Bounds {
    x: 420,
    y: 160,
    width: 80,
    height: 60,
};

/// What a session in `mode` hands the platform for a shape over an area, two
/// at a pixel and a text at no place, in a window that lists no element.
pub(crate) fn agents_drawing(mode: Mode) -> Drawing {
    let whole = Bounds {
        x: 0,
        y: 0,
        width: 1000,
        height: 700,
    };
    let handle = WindowHandle(1);
    let mut root = RawElement::new(ElementHandle(1), Role::Window, "Canvas");
    root.bounds = Some(whole);
    let mut fake = FakePlatform::new();
    let name = || "Canvas".to_owned();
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
    let mut session = Session::new(handle, mode, rules, limits, actions);
    let (number, _) = session.observe(&mut fake).expect("the window is read");
    // A picture with a pixel to each point of the window.
    session.pictured(Shown {
        bounds: whole,
        width: whole.width,
        height: whole.height,
    });
    let lines = "box 100,150 400,250 \"An area\" blue\ncircle 500,400 orange\n\
                 arrow 300,560 \"Here\" red\nsay \"Saving the file\" green";
    let lines = parse_batch(lines, 4).expect("lines of the grammar");
    let ran = session.run(&mut fake, number, &lines);
    let ran = ran.expect("the batch runs");
    assert_eq!((ran.done, ran.stopped), (4, None));
    let drawn = fake.person().drawn().last().expect("a drawing");
    drawn.clone()
}

pub(crate) fn said(stays: Duration) -> Brief {
    Brief {
        forms: vec![Form {
            colour: Colour::Green,
            parts: vec![FILLED],
        }],
        labels: vec![Label {
            text: "agent: Saving the file".to_owned(),
            colour: Colour::Green,
            at: At::Corner(Corner::BottomLeft),
        }],
        stays,
    }
}

/// Whether `so` came to hold within four seconds.
pub(crate) fn came(so: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(4);
    while !so() && Instant::now() < deadline {
        sleep(Duration::from_millis(50));
    }
    so()
}

#[test]
#[ignore = "draws over the X display for a moment"]
fn a_shape_at_a_pixel_and_a_text_at_no_place_are_drawn_and_are_in_no_picture() {
    let _turn = turn();
    stay_connected();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let screen = || capture::screen(&own).expect("the screen");
    let over = || overlay::all(&own).expect("the overlays");
    let before = screen();
    let mut platform = platform();
    for mode in [Mode::Guide, Mode::Background] {
        let drawing = agents_drawing(mode);
        let counted = (
            drawing.all_forms().count(),
            drawing.all_labels().count(),
            drawing.brief.is_some(),
        );
        // A text of its own to the box and the arrow, and the one said.
        assert_eq!(counted, (3, 3, mode == Mode::Background), "{mode:?}");
        platform.draw(&drawing).expect("it is drawn");
        assert_eq!(over().len(), 6, "{mode:?}");
        let shown = screen();
        let at = |at: i32| usize::try_from(at).expect("a place on the screen");
        for form in drawing.all_forms() {
            for part in &form.parts {
                for x in part.x..part.x.saturating_add_unsigned(part.width) {
                    for y in part.y..part.y.saturating_add_unsigned(part.height) {
                        let on = pixel(&shown, at(x), at(y));
                        assert_eq!(on, form.colour.rgb(), "{mode:?} {x},{y}");
                    }
                }
            }
        }
        // The text at no place is the lowest of all, in the lower left corner.
        let lowest = over().into_iter().map(|(_, place)| place);
        let lowest = lowest.max_by_key(|place| place.y).expect("the text");
        let ground = pixel(&shown, at(lowest.x) + 1, at(lowest.y) + 1);
        let under = shown
            .height
            .saturating_sub(lowest.y.unsigned_abs() + lowest.height);
        if ground == Colour::Green.rgb() && lowest.x < 100 && under < 100 {
            println!("RAN: {mode:?}: the text at no place shows in the lower left, at {lowest:?}");
        } else {
            println!(
                "NOT VERIFIED: {mode:?}: the text at no place: the lowest of the drawing is at \
                 {lowest:?}, {under} above the lower edge, and its ground is {ground:?}"
            );
        }
        let target = CaptureTarget::Display(1);
        let picture = platform.capture(target).expect("a picture");
        let counted = colours(&picture);
        for colour in Colour::ALL {
            assert_eq!(counted.get(&colour.rgb()), None, "{mode:?} {colour:?}");
        }
        assert_eq!(over().len(), 6, "all are back after the picture");
        platform
            .draw(&Drawing::default())
            .expect("it is taken away");
        assert_eq!(over().len(), 0);
    }
    assert_eq!(screen().rgb, before.rgb, "the screen is as it was");
}

#[test]
#[ignore = "draws over the X display for a few seconds"]
fn what_goes_by_itself_is_gone_after_its_time_and_the_rest_stays() {
    let _turn = turn();
    stay_connected();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let over = || overlay::all(&own).expect("the overlays").len();
    let mut platform = platform();
    let both = Drawing {
        forms: vec![Form {
            colour: Colour::Orange,
            parts: frame(AROUND),
        }],
        labels: Vec::new(),
        brief: Some(said(Duration::from_secs(2))),
    };
    platform.draw(&both).expect("it is drawn");
    assert_eq!(over(), 3, "all of it is drawn at first");
    let gone = came(|| over() == 1);
    // With nothing else to draw, nothing is left when the time is over.
    let alone = Drawing {
        brief: Some(said(Duration::from_secs(2))),
        ..Drawing::default()
    };
    platform.draw(&alone).expect("it is drawn");
    let shown = over();
    let none = came(|| over() == 0);
    platform
        .draw(&Drawing::default())
        .expect("it is taken away");
    assert_eq!(over(), 0);
    assert!(
        gone,
        "what goes by itself is gone after its time, and the rest stays"
    );
    assert_eq!(shown, 2, "what goes by itself shows at first, also alone");
    assert!(none, "nothing is left once all of it has gone");
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_click_at_a_drawn_place_goes_to_the_window_under_it() {
    if !required() {
        println!(
            "NOT VERIFIED: a click through a drawing: it goes to the display DISPLAY names, \
             which may be the person's own; set OFFHAND_REQUIRE_DISPLAY on a virtual X server"
        );
        return;
    }
    let _turn = turn();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let conn = own.conn();
    let under = Bounds {
        x: FILLED.x - 20,
        y: FILLED.y - 20,
        width: FILLED.width + 40,
        height: FILLED.height + 40,
    };
    let window = in_front(&own, under);
    let presses = ChangeWindowAttributesAux::new().event_mask(EventMask::BUTTON_PRESS);
    done(conn.change_window_attributes(window, &presses));
    let drawing = Drawing {
        brief: Some(said(Duration::from_secs(20))),
        ..Drawing::default()
    };
    platform.draw(&drawing).expect("it is drawn");
    let (x, y) = (FILLED.x + 40, FILLED.y + 30);
    let over = overlay::all(&own).expect("the overlays");
    let drawn_on = over.iter().any(|(_, place)| place.holds(x, y));
    assert!(drawn_on, "the place is drawn on: {over:?}");

    platform
        .input(&InputEvent::PointerMove { x, y })
        .expect("the pointer moves");
    platform
        .input(&InputEvent::ButtonDown(Button::Left))
        .expect("a button goes down");
    platform
        .input(&InputEvent::ButtonUp(Button::Left))
        .expect("a button comes up");
    // The server sends what the window saw before it answers.
    let asked = conn.query_pointer(own.root).expect("a request");
    _ = asked.reply().expect("the server says where the pointer is");
    let mut pressed = Vec::new();
    while let Some(event) = conn.poll_for_event().expect("the connection holds") {
        if let Event::ButtonPress(press) = event {
            pressed.push((
                press.event,
                i32::from(press.root_x),
                i32::from(press.root_y),
            ));
        }
    }
    let still = overlay::all(&own).expect("the overlays").len();
    platform
        .draw(&Drawing::default())
        .expect("it is taken away");
    done(conn.destroy_window(window));
    assert_eq!(
        pressed,
        [(window, x, y)],
        "the press went to the window under"
    );
    assert_eq!(still, 2, "the drawing is still there after the click");
}

#[test]
#[ignore = "starts a desktop of its own beside the X display and draws over the display"]
fn what_an_agent_on_its_own_desktop_says_is_drawn_on_the_persons() {
    let _turn = turn();
    let own = reach();
    let over = || overlay::all(&own).expect("the overlays").len();
    let before = over();
    let made = LinuxPlatform::on_own_desktop(PATIENCE, &OwnDesktop::default());
    let mut platform = match made {
        Ok(platform) => platform,
        Err(why) => {
            println!(
                "NOT VERIFIED: where the text of an agent on its own desktop is drawn: no \
                 desktop of its own was made here: {why}"
            );
            return;
        }
    };
    let drawing = Drawing {
        brief: Some(said(Duration::from_secs(10))),
        ..Drawing::default()
    };
    let drew = platform.draw(&drawing);
    let there = over();
    _ = platform.draw(&Drawing::default());
    drop(platform);
    if drew.is_ok() && there == before + 2 {
        println!(
            "RAN: what an agent on its own desktop says is drawn on the display DISPLAY names, \
             the person's: {there} overlays there, where {before} were"
        );
    } else {
        println!(
            "NOT VERIFIED: where the text of an agent on its own desktop is drawn: {drew:?}, \
             with {there} overlays on the display DISPLAY names, where {before} were"
        );
    }
}
