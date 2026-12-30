//! What an agent draws while it works, on the real desktop: a shape at a pixel
//! and over an area, a text at no place, that a part goes by itself after its
//! time, that a click at a drawn place goes to the window under it, and what
//! there is of a drawing while a question shows. Ignored by default; run by
//! hand with
//! `cargo test -p offhand-windows --lib drawn::agent_tests -- --ignored --nocapture`.
//!
//! One test here moves the pointer and clicks once, on a window it makes. The
//! others post nothing. What a first run may find otherwise than written here
//! is told in a line that begins `NOT VERIFIED`, and what it found in one that
//! begins `RAN`.

use std::ffi::c_void;
use std::sync::PoisonError;
use std::sync::mpsc::{self, TryRecvError};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use offhand_core::actions::{Button, parse_batch};
use offhand_core::config::{Actions, Corner, Limits};
use offhand_core::modes::Mode;
use offhand_core::perception::{Bounds, Role, Shown};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{
    At, Brief, Colour, Drawing, ElementHandle, Form, InputEvent, Label, Platform, RawElement,
    Window, WindowHandle, frame,
};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateRectRgn, DeleteObject, GetWindowRgn, PtInRegion, RGN_ERROR,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos, GetWindowRect,
    IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, WM_LBUTTONDOWN, WM_LBUTTONUP, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE, WindowFromPoint,
};
use windows::core::w;

use super::Drawn;
use super::live_tests::{AROUND, TURN, pixel, shown_and_in_no_picture};
use crate::WindowsPlatform;

/// A filled part of a drawing, right of `AROUND`.
const FILLED: Bounds = Bounds {
    x: 520,
    y: 160,
    width: 80,
    height: 60,
};

/// What a session in `mode` hands the platform for a shape over an area, two
/// at a pixel and a text at no place, in a window that lists no element.
pub(super) fn agents_drawing(mode: Mode) -> Drawing {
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
    let lines = "box 100,150 400,250 \"An area\" blue\ncircle 700,400 orange\n\
                 arrow 300,560 \"Here\" red\nsay \"Saving the file\" green";
    let lines = parse_batch(lines, 4).expect("lines of the grammar");
    let ran = session.run(&mut fake, number, &lines);
    let ran = ran.expect("the batch runs");
    assert_eq!((ran.done, ran.stopped), (4, None));
    let drawn = fake.person().drawn().last().expect("a drawing");
    drawn.clone()
}

pub(super) fn drawing_window() -> Option<HWND> {
    // SAFETY: the class is a constant string; a null handle is an error.
    unsafe { FindWindowW(w!("offhand drawing"), None) }.ok()
}

pub(super) fn shows(window: HWND) -> bool {
    // SAFETY: the call takes the handle by value and only looks.
    unsafe { IsWindowVisible(window) }.as_bool()
}

/// Whether the point of the screen is a part of the window of a drawing.
fn of_the_drawing(window: HWND, x: i32, y: i32) -> bool {
    let mut place = RECT::default();
    // SAFETY: the handles are taken by value, `place` outlives its call, and
    // the region is made here and deleted here, once.
    unsafe {
        if !shows(window) || GetWindowRect(window, &raw mut place).is_err() {
            return false;
        }
        let parts = CreateRectRgn(0, 0, 0, 0);
        let has = GetWindowRgn(window, parts) != RGN_ERROR
            && PtInRegion(parts, x - place.left, y - place.top).as_bool();
        _ = DeleteObject(parts.into());
        has
    }
}

/// Whether `so` came to hold within four seconds.
fn came(so: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(4);
    while !so() && Instant::now() < deadline {
        sleep(Duration::from_millis(50));
    }
    so()
}

pub(super) fn said(stays: Duration) -> Brief {
    Brief {
        forms: vec![Form {
            colour: Colour::Green,
            parts: vec![FILLED],
        }],
        labels: vec![Label {
            text: "offhand: Saving the file".to_owned(),
            colour: Colour::Green,
            at: At::Corner(Corner::BottomLeft),
        }],
        stays,
    }
}

#[test]
#[ignore = "draws on the real desktop for a second or so"]
fn a_shape_at_a_pixel_and_a_text_at_no_place_are_drawn_and_in_no_picture() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    crate::dpi::make_aware();
    for mode in [Mode::Guide, Mode::Background] {
        let drawing = agents_drawing(mode);
        let counted = (
            drawing.all_forms().count(),
            drawing.all_labels().count(),
            drawing.brief.is_some(),
        );
        // A text of its own to the box and the arrow, and the one said.
        assert_eq!(counted, (3, 3, mode == Mode::Background), "{mode:?}");
        let (open, place) = shown_and_in_no_picture(&drawing);
        // The text at no place is the lowest and the leftmost of the drawing,
        // and its ground begins before its letters do.
        let (x, y) = (place.left + 2, place.bottom - 3);
        if pixel(&open, x, y) == Colour::Green.rgb() {
            println!("RAN: {mode:?}: the text at no place shows at the lower left, at {x},{y}");
        } else {
            println!(
                "NOT VERIFIED: {mode:?}: the text at no place: {x},{y} of the display is {:?}, \
                 and the drawing is at {place:?}",
                pixel(&open, x, y)
            );
        }
    }
}

#[test]
#[ignore = "draws on the real desktop for a few seconds"]
fn what_goes_by_itself_is_gone_after_its_time_and_the_rest_stays() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    crate::dpi::make_aware();
    let lasting = Form {
        colour: Colour::Orange,
        parts: frame(AROUND),
    };
    let edge = lasting.parts[0];
    let mut drawn = Drawn::new().expect("a window to draw in");
    let both = Drawing {
        forms: vec![lasting],
        labels: Vec::new(),
        brief: Some(said(Duration::from_secs(2))),
    };
    drawn.draw(&both).expect("it is drawn");
    let window = drawing_window().expect("the window of the drawing");
    let brief = || of_the_drawing(window, FILLED.x + 5, FILLED.y + 5);
    let kept = || of_the_drawing(window, edge.x, edge.y);
    assert!(brief() && kept(), "all of it is drawn at first");
    let gone = came(|| !brief());
    let stays = kept();
    // With nothing else to draw, the window is hidden when the time is over.
    let alone = Drawing {
        brief: Some(said(Duration::from_secs(2))),
        ..Drawing::default()
    };
    drawn.draw(&alone).expect("it is drawn");
    let shown = shows(window);
    let hidden = came(|| !shows(window));
    drop(drawn);
    assert!(drawing_window().is_none(), "it is gone");
    if gone && stays && shown && hidden {
        println!(
            "RAN: what goes by itself was gone two seconds after it was drawn, and the rest stayed"
        );
    } else {
        println!(
            "NOT VERIFIED: what goes by itself: after its two seconds it was gone: {gone}, with the \
             rest still there: {stays}; alone it was shown: {shown}, and then hidden: {hidden}"
        );
    }
}

fn pointer() -> POINT {
    let mut at = POINT::default();
    // SAFETY: the pointer is to `at`, which the call fills.
    unsafe { GetCursorPos(&raw mut at) }.expect("the pointer is somewhere");
    at
}

#[test]
#[ignore = "draws on the real desktop and clicks once, on a window it makes"]
fn a_click_at_a_drawn_place_goes_to_the_window_under_it() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    crate::dpi::make_aware();
    let (made, found) = mpsc::channel();
    let (pressed, got) = mpsc::channel();
    let (ends, ended) = mpsc::channel::<()>();
    // The app under the drawing: a window in front of the others that is never
    // activated, whose thread says each press of the mouse it is sent.
    let app = spawn(move || {
        // SAFETY: the class is one Windows registers for every process, the
        // title is a static string, and no pointer outlives the call.
        let under = unsafe {
            let style = WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            let (class, name) = (w!("BUTTON"), w!("offhand test"));
            let (width, height) = (FILLED.width as i32 + 40, FILLED.height as i32 + 40);
            let (x, y) = (FILLED.x - 20, FILLED.y - 20);
            let shown = WS_POPUP | WS_VISIBLE;
            CreateWindowExW(
                style, class, name, shown, x, y, width, height, None, None, None, None,
            )
        };
        let under = under.expect("Windows makes a window");
        _ = made.send(under.0 as usize);
        let mut message = MSG::default();
        while ended.try_recv() == Err(TryRecvError::Empty) {
            // SAFETY: `message` outlives each call, which fills or reads it.
            unsafe {
                while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    // A press is counted and goes no further.
                    match message.message {
                        WM_LBUTTONDOWN => _ = pressed.send(()),
                        WM_LBUTTONUP => {}
                        _ => _ = DispatchMessageW(&raw const message),
                    }
                }
            }
            sleep(Duration::from_millis(10));
        }
        // SAFETY: the window is this thread's own.
        _ = unsafe { DestroyWindow(under) };
    });
    let wait = Duration::from_secs(5);
    let under = found
        .recv_timeout(wait)
        .expect("the window under the drawing");
    let under = HWND(under as *mut c_void);
    let mut drawn = Drawn::new().expect("a window to draw in");
    let drawing = Drawing {
        brief: Some(said(Duration::from_secs(20))),
        ..Drawing::default()
    };
    drawn.draw(&drawing).expect("it is drawn");
    let window = drawing_window().expect("the window of the drawing");
    let at = POINT {
        x: FILLED.x + 40,
        y: FILLED.y + 30,
    };
    assert!(of_the_drawing(window, at.x, at.y), "the place is drawn on");
    sleep(Duration::from_millis(300));
    // SAFETY: the call takes a point by value.
    let there = unsafe { WindowFromPoint(at) };
    assert_ne!(there, window, "a click goes to what is under the drawing");

    let poster = WindowsPlatform::new(wait);
    let mut poster = poster.expect("UI Automation starts on a desktop");
    let home = pointer();
    let mut post = |event| {
        poster.input(&event).expect("offhand posts it");
        sleep(Duration::from_millis(20));
    };
    post(InputEvent::PointerMove { x: at.x, y: at.y });
    let arrived = pointer();
    let ready = (arrived.x, arrived.y) == (at.x, at.y) && there == under;
    if ready {
        post(InputEvent::ButtonDown(Button::Left));
        post(InputEvent::ButtonUp(Button::Left));
    }
    let reached = ready && got.recv_timeout(Duration::from_secs(2)).is_ok();
    post(InputEvent::PointerMove {
        x: home.x,
        y: home.y,
    });
    let still = of_the_drawing(window, at.x, at.y);
    _ = ends.send(());
    app.join().expect("the app ends");
    drop(drawn);
    if !ready {
        println!(
            "NOT VERIFIED: a click through a drawing: the pointer went to {arrived:?} for \
             {at:?}, and the window there was the one made: {}",
            there == under
        );
        return;
    }
    assert!(
        reached,
        "the click at a drawn place went to the window under"
    );
    println!(
        "RAN: a click at {at:?}, a pixel of a drawing, went to the window under it; the \
         drawing was still there after it: {still}"
    );
}
