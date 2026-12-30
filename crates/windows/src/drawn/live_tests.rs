//! What offhand draws over the person's desktop. Ignored by default, since it
//! draws on the real screen for three seconds; run by hand with
//! `cargo test -p offhand-windows --lib drawn::live_tests -- --ignored --nocapture`,
//! and look: an orange frame, and a blue bar in the upper right corner.
//!
//! It clicks nothing, and moves nothing. It asks Windows that the window in
//! front stays the same, that a click would go to what is under the bar, and
//! that no picture of the display holds the drawing.
//!
//! The second test draws what guide mode does, a shape of each kind down the
//! left of the main display, for a second or so, and asks the same of each.

use std::sync::{Mutex, PoisonError};
use std::thread::sleep;
use std::time::Duration;

use offhand_core::actions::{ShapeKind, parse_batch};
use offhand_core::config::{Actions, Corner, Limits};
use offhand_core::modes::Mode;
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{
    At, Captured, Colour, Drawing, ElementHandle, Form, Label, RawElement, Window, WindowHandle,
    frame,
};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateRectRgn, DeleteObject, GetWindowRgn, PtInRegion, RGN_ERROR,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, GetWindowDisplayAffinity, GetWindowRect, IsWindowVisible,
    SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WindowFromPoint,
};
use windows::core::w;

use super::Drawn;

pub(super) const AROUND: Bounds = Bounds {
    x: 200,
    y: 150,
    width: 240,
    height: 120,
};

/// The tests here take turns: each looks for the one window of a drawing.
pub(super) static TURN: Mutex<()> = Mutex::new(());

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

pub(super) fn pixel(picture: &Captured, x: i32, y: i32) -> [u8; 3] {
    let at = (y as usize * picture.width as usize + x as usize) * 3;
    [picture.rgb[at], picture.rgb[at + 1], picture.rgb[at + 2]]
}

/// Each pixel of each form of `drawing`, with the colour it is drawn in.
fn pixels(drawing: &Drawing) -> impl Iterator<Item = (i32, i32, [u8; 3])> {
    let parts = drawing.all_forms().flat_map(|form| {
        let colour = form.colour.rgb();
        form.parts.iter().map(move |part| (*part, colour))
    });
    parts.flat_map(|(part, colour)| {
        let across = part.x..part.x.saturating_add_unsigned(part.width);
        let down = part.y..part.y.saturating_add_unsigned(part.height);
        across.flat_map(move |x| down.clone().map(move |y| (x, y, colour)))
    })
}

#[test]
#[ignore = "draws on the real desktop for a second or so"]
fn every_shape_of_guide_mode_is_drawn_and_is_in_no_picture() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    crate::dpi::make_aware();
    let drawing = guide_drawing();
    // A note is its text alone, and every other kind a form with its text.
    let kinds = ShapeKind::ALL.len();
    assert_eq!(
        (drawing.forms.len(), drawing.labels.len()),
        (kinds - 1, kinds)
    );
    shown_and_in_no_picture(&drawing);
}

/// Draws `drawing` and asks of it what is asked of all that offhand draws: the
/// window in front stays, a click at each pixel of a form goes under it, and
/// no picture of the display holds it. Gives the picture that does hold it,
/// taken once Windows is not asked to keep the window out, and its place.
pub(super) fn shown_and_in_no_picture(drawing: &Drawing) -> (Captured, RECT) {
    let picture = || crate::capture::display(1).expect("a picture of the display");
    let before = picture();
    let mut drawn = Drawn::new().expect("a window to draw in");
    // SAFETY: the call takes no argument.
    let front = unsafe { GetForegroundWindow() };
    drawn.draw(drawing).expect("it is drawn");
    let class = w!("offhand drawing");
    // SAFETY: the class is a constant string; a null handle is an error.
    let window = unsafe { FindWindowW(class, None) }.expect("the window of the drawing");
    let (mut place, mut kept) = (RECT::default(), 0);
    // SAFETY: each call takes a handle by value, `place` and `kept` outlive
    // their own, and the region is made here for Windows to fill.
    let parts = unsafe {
        GetWindowRect(window, &raw mut place).expect("its place");
        GetWindowDisplayAffinity(window, &raw mut kept).expect("what keeps it out");
        assert!(IsWindowVisible(window).as_bool());
        assert_eq!(GetForegroundWindow(), front, "the person's window stays");
        let parts = CreateRectRgn(0, 0, 0, 0);
        assert_ne!(GetWindowRgn(window, parts), RGN_ERROR);
        parts
    };
    assert_eq!(kept, WDA_EXCLUDEFROMCAPTURE.0, "out of every capture");
    for (x, y, _) in pixels(drawing) {
        // SAFETY: the region is the one made above, and both calls take
        // numbers by value.
        unsafe {
            let inside = PtInRegion(parts, x - place.left, y - place.top);
            assert!(inside.as_bool(), "{x},{y} is of the window");
            let under = WindowFromPoint(POINT { x, y });
            assert_ne!(under, window, "a click at {x},{y} goes under it");
        }
    }
    // SAFETY: the region was made here and goes once.
    _ = unsafe { DeleteObject(parts.into()) };
    // Time for Windows to show it, were it not kept out.
    sleep(Duration::from_millis(300));
    let shown = picture();
    assert!(place.left >= 0 && place.top >= 0, "{place:?}");
    assert!(
        place.right.unsigned_abs() <= shown.width && place.bottom.unsigned_abs() <= shown.height
    );
    // In the place of the window, texts and all, no pixel took a colour of the
    // drawing: one of that colour had it before.
    let colours = Colour::ALL.map(Colour::rgb);
    for y in place.top..place.bottom {
        for x in place.left..place.right {
            let (was, now) = (pixel(&before, x, y), pixel(&shown, x, y));
            assert!(now == was || !colours.contains(&now), "{x},{y}: {now:?}");
        }
    }
    // The same picture holds every pixel of every shape once Windows is not
    // asked to keep the window out, so they were on the screen all along.
    // SAFETY: the window is this process's, and the call takes numbers.
    unsafe { SetWindowDisplayAffinity(window, WDA_NONE) }.expect("it may be captured");
    let seen =
        |picture: &Captured| pixels(drawing).all(|(x, y, colour)| pixel(picture, x, y) == colour);
    let mut open = picture();
    for _ in 0..30 {
        if seen(&open) {
            break;
        }
        sleep(Duration::from_millis(100));
        open = picture();
    }
    let missing = pixels(drawing).find(|(x, y, colour)| pixel(&open, *x, *y) != *colour);
    assert_eq!(missing, None, "a pixel of a shape that the screen lacks");
    drop(drawn);
    // SAFETY: as above.
    assert!(unsafe { FindWindowW(class, None) }.is_err(), "it is gone");
    (open, place)
}

#[test]
#[ignore = "draws on the real desktop for three seconds"]
fn a_frame_and_a_bar_take_nothing_from_the_person() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    crate::dpi::make_aware();
    let mut drawn = Drawn::new().expect("a window to draw in");
    // SAFETY: the call takes no argument.
    let front = unsafe { GetForegroundWindow() };
    let drawing = Drawing {
        forms: vec![Form {
            colour: Colour::Orange,
            parts: frame(AROUND),
        }],
        labels: vec![Label {
            text: "offhand  line 1: click \"Save\"  (esc 2 times stops it)".to_owned(),
            colour: Colour::Blue,
            at: At::Corner(Corner::TopRight),
        }],
        brief: None,
    };
    for _ in 0..2 {
        drawn.draw(&drawing).expect("it is drawn");
    }
    let class = w!("offhand drawing");
    // SAFETY: the class is a constant string; a null handle is an error.
    let window = unsafe { FindWindowW(class, None) }.expect("the window of the drawing");
    let mut place = RECT::default();
    // SAFETY: each call takes a handle by value, and `place` outlives its own.
    unsafe {
        GetWindowRect(window, &raw mut place).expect("its place");
        assert!(IsWindowVisible(window).as_bool());
        assert_eq!(GetForegroundWindow(), front, "the person's window stays");
    }
    assert_eq!((place.left, place.bottom), (196, 274), "{place:?}");
    let on_the_bar = POINT {
        x: place.right - 20,
        y: place.top + 5,
    };
    // SAFETY: the call takes a point by value.
    let under = unsafe { WindowFromPoint(on_the_bar) };
    assert_ne!(under, window, "a click goes to what is under it");
    let picture = crate::capture::display(1).expect("a picture of the display");
    let orange = Colour::Orange.rgb();
    let row = picture.width as usize * 3;
    // The line above the framed place, 240 pixels long.
    let line = &picture.rgb[row * 148 + 200 * 3..row * 148 + 440 * 3];
    let pixels = line.as_chunks::<3>().0.iter();
    assert!(pixels.filter(|pixel| **pixel == orange).count() < 10);
    sleep(Duration::from_secs(3));
    drop(drawn);
    // SAFETY: as above.
    assert!(unsafe { FindWindowW(class, None) }.is_err(), "it is gone");
}
