//! What a read, an action and posted input say of a window that Windows
//! calls hung, which it does some 5 s after the window's thread last took a
//! message, on a desktop of offhand's own: nothing is asked of the app and
//! nothing is sent to it, but the release of a button that is down. So it
//! is for a window inside that hangs alone. Before that the app is only
//! busy, and is waited for as long as a request may take. Ignored by
//! default; run one at a time by name, with
//! `cargo test -p offhand-windows --test own_hung -- --ignored --exact
//! input_posted_to_a_hung_window_is_not_queued --nocapture`.
//! The five of a hung window take some 7 s each, the three of a busy one
//! some 4 s: 45 s in all. Each prints, in lines that begin `RAN:`, when
//! Windows called the window hung, how long each call took and what it
//! said, and what the window held once it was awake again.
//!
//! The window is a stand-in's (`own_hung_desk`), which sleeps until its
//! test wakes it. Nothing comes onto the person's screen, and what is
//! posted is posted to the stand-in's window.

#![cfg(windows)]

#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_hung_desk;
#[allow(dead_code)]
mod own_stand_in;

use std::time::Duration;

use offhand_core::actions::{Button, Direction};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{
    CaptureTarget, DragPart, ElementAction, Platform, Posted, RawElement,
};
use own_hung_desk::{Sleeper, refused, timed};
use own_stand_in::REQUEST;

/// Not a test: what the copy of this program runs. Alone it does nothing.
#[test]
#[ignore = "the stand-in the other tests start"]
fn stand_in_window() {
    own_hung_desk::stand_in();
}

/// The screen point in the middle of `element`.
fn middle(element: &RawElement) -> (i32, i32) {
    let bounds = element.bounds.expect("the element shows");
    let half = |length: u32| i32::try_from(length / 2).expect("a length on a screen");
    (
        bounds.x + half(bounds.width),
        bounds.y + half(bounds.height),
    )
}

fn set() -> ElementAction {
    ElementAction::SetValue("text".to_owned())
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn each_read_of_a_hung_window_says_so_and_asks_nothing() {
    let mut it = Sleeper::new().sleep(false, true);
    let window = it.desk.window;
    let sleep = it.part(false, Role::Button, "Sleep");
    let (x, y) = middle(&sleep);
    let platform = &mut it.desk.platform;
    let one = || platform.element(sleep.handle).map(|now| now.name);
    refused(false, timed("one element", one));
    let all = || platform.snapshot(window).map(drop);
    refused(false, timed("all of the window", all));
    refused(false, timed("what moved", || platform.moved(window)));
    let picture = || platform.capture(CaptureTarget::Window(window)).map(drop);
    refused(false, timed("the picture", picture));
    let focused = || platform.focused(window).map(drop);
    refused(false, timed("the element with the keyboard", focused));
    let there = || platform.element_at(window, x, y).map(drop);
    refused(false, timed("what is at a point", there));
    it.woken().desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn an_action_on_an_element_with_no_name_in_a_hung_window_is_not_sent() {
    let mut it = Sleeper::new().sleep(false, true);
    let button = it.part(false, Role::Button, "").handle;
    let field = it.part(false, Role::TextField, "").handle;
    let platform = &mut it.desk.platform;
    let press = || platform.act(button, &ElementAction::Press);
    refused(false, timed("a press", press));
    refused(false, timed("a set", || platform.act(field, &set())));
    // The app took messages again, and neither was among them.
    let it = it.woken();
    let (mark, holds) = it.mark(false);
    assert_eq!((mark.as_str(), holds.as_deref()), ("idle", Some("")));
    it.desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn input_posted_to_a_hung_window_is_not_queued() {
    let mut it = Sleeper::new().sleep(false, true);
    let window = it.desk.window;
    let (x, y) = middle(&it.part(false, Role::Button, ""));
    let to = it.part(false, Role::TextField, "").handle;
    let (button, direction, text) = (Button::Left, Direction::Down, "text".to_owned());
    let posts = [
        Posted::Click {
            x,
            y,
            button,
            double: false,
        },
        Posted::Wheel {
            x,
            y,
            direction,
            amount: 1,
        },
        Posted::Text { to, text },
    ];
    for what in posts {
        let post = || it.desk.platform.post(window, &what);
        refused(false, timed(&format!("{what:?}"), post));
    }
    let it = it.woken();
    let (mark, holds) = it.mark(false);
    assert_eq!((mark.as_str(), holds.as_deref()), ("idle", Some("")));
    it.desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn the_button_of_a_drag_comes_up_in_a_window_that_hung_since_it_went_down() {
    let mut it = Sleeper::new();
    let window = it.desk.window;
    // A point of the window that none of its controls is at.
    let all = it.root.bounds.expect("the window shows");
    let high = i32::try_from(all.height).expect("a height on a screen");
    let (x, y) = (all.x + 100, all.y + high - 60);
    let part = |part| Posted::Drag { x, y, part };
    let down = it.desk.platform.post(window, &part(DragPart::Press));
    assert_eq!(down, Ok(()));
    let mut it = it.sleep(false, true);
    let platform = &mut it.desk.platform;
    let up = || platform.post(window, &part(DragPart::Release));
    assert_eq!(timed("the release", up).1, Ok(()));
    // No button goes down there from then on.
    let again = || platform.post(window, &part(DragPart::Press));
    refused(false, timed("another press", again));
    let it = it.woken();
    assert_eq!(it.mark(false).0, "up");
    it.desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn what_is_in_a_hung_window_inside_is_not_read_and_not_acted_on() {
    let mut it = Sleeper::new().sleep(true, true);
    let window = it.desk.window;
    let sleep = it.part(true, Role::Button, "Inner sleep").handle;
    let button = it.part(true, Role::Button, "");
    let outside = it.part(false, Role::Button, "Sleep").handle;
    let (x, y) = middle(&button);
    // The read of the element with the keyboard is held to its answer only
    // where Windows says that the keyboard is in there.
    let inside = it.keyboard_in_a_hung_window_inside();
    let platform = &mut it.desk.platform;
    let one = || platform.element(sleep).map(|now| now.name);
    refused(true, timed("one element inside", one));
    let press = || platform.act(button.handle, &ElementAction::Press);
    refused(true, timed("a press inside", press));
    let there = || platform.element_at(window, x, y).map(drop);
    refused(true, timed("what is at a point inside", there));
    let click = Posted::Click {
        x,
        y,
        button: Button::Left,
        double: false,
    };
    refused(
        true,
        timed("a click inside", || platform.post(window, &click)),
    );
    let focused = || platform.focused(window).map(drop);
    let focused = timed("the element with the keyboard", focused);
    println!("RAN: Windows says the keyboard is in the hung window inside: {inside}");
    if inside {
        refused(true, focused);
    }
    // What is outside it answers as ever.
    let one = || platform.element(outside).map(|now| now.name);
    assert_eq!(timed("one element outside", one).1, Ok("Sleep".to_owned()));
    let all = || platform.snapshot(window).map(drop);
    refused(true, timed("all of the window", all));
    let it = it.woken();
    assert_eq!(it.mark(true).0, "idle");
    it.desk.end();
}

/// Holds that `said` is that the app did not answer in the time a request
/// may take, after that time, and that nothing was asked of the element.
fn waited((took, said): (Duration, Result<(), Error>)) {
    let said = said.expect_err("the app is busy for longer than a request may take");
    assert_eq!(said.code, ErrorCode::Io, "{said:?}");
    assert!(said.message.contains("did not answer in time"), "{said:?}");
    assert!(!said.message.contains("may have been done"), "{said:?}");
    assert!(
        REQUEST * 9 / 10 < took && took < REQUEST * 3 / 2,
        "{took:?}"
    );
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_read_of_an_element_of_a_busy_window_waits_as_long_as_a_request_may() {
    let mut it = Sleeper::new().sleep(false, false);
    let sleep = it.part(false, Role::Button, "Sleep").handle;
    let read = || it.desk.platform.element(sleep).map(drop);
    waited(timed("one element", read));
    it.desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_press_of_a_button_with_no_name_in_a_busy_window_waits_and_is_not_sent() {
    let mut it = Sleeper::new().sleep(false, false);
    let button = it.part(false, Role::Button, "").handle;
    let press = || it.desk.platform.act(button, &ElementAction::Press);
    waited(timed("a press", press));
    it.desk.end();
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn a_set_of_a_field_with_no_name_in_a_busy_window_waits_and_is_not_sent() {
    let mut it = Sleeper::new().sleep(false, false);
    let field = it.part(false, Role::TextField, "").handle;
    waited(timed("a set", || it.desk.platform.act(field, &set())));
    it.desk.end();
}
