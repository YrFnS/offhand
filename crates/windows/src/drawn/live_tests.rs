//! What offhand draws over the person's desktop. Ignored by default, since it
//! draws on the real screen for three seconds; run by hand with
//! `cargo test -p offhand-windows --lib drawn::live_tests -- --ignored --nocapture`,
//! and look: an orange frame, and a blue bar in the upper right corner.
//!
//! It clicks nothing, and moves nothing. It asks Windows that the window in
//! front stays the same, that a click would go to what is under the bar, and
//! that no picture of the display holds the drawing.

use std::thread::sleep;
use std::time::Duration;

use offhand_core::config::Corner;
use offhand_core::perception::Bounds;
use offhand_core::platform::{At, Colour, Drawing, Form, Label, frame};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, GetWindowRect, IsWindowVisible, WindowFromPoint,
};
use windows::core::w;

use super::Drawn;

const AROUND: Bounds = Bounds {
    x: 200,
    y: 150,
    width: 240,
    height: 120,
};

#[test]
#[ignore = "draws on the real desktop for three seconds"]
fn a_frame_and_a_bar_take_nothing_from_the_person() {
    crate::dpi::make_aware();
    let drawn = Drawn::new().expect("a window to draw in");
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
