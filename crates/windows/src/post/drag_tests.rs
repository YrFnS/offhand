//! What is posted for a line whose window has changed: the parts of a drag
//! after its press, a click behind a dialog, and anything for a window that
//! is no longer the listed one. The windows are this test's own and are
//! never shown, and what is posted to them is read back from their queue.

use std::cell::Cell;
use std::time::Duration;

use offhand_core::actions::{Button, Direction, Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{DragPart, ElementHandle, Menu, Posted};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, MSG, PM_REMOVE, PeekMessageW, SetParent, WINDOW_EX_STYLE,
    WM_LBUTTONUP, WM_MOUSEFIRST, WM_MOUSELAST, WM_MOUSEMOVE, WS_CHILD, WS_POPUP,
};
use windows::core::w;

use super::Pressed;
use super::click::{LEFT_DOWN, innermost, screen};
use super::drag::{maker, post, told_as};
use crate::tree::TreeReader;

/// A window of this thread's that is not shown, inside `parent` if given.
fn made(parent: Option<HWND>) -> HWND {
    let style = if parent.is_some() { WS_CHILD } else { WS_POPUP };
    // SAFETY: the class is one Windows registers for every process, the
    // title is a static string, and no pointer outlives the call.
    let made = unsafe {
        let (class, title) = (w!("STATIC"), w!("offhand test"));
        let plain = WINDOW_EX_STYLE(0);
        CreateWindowExW(
            plain, class, title, style, 0, 0, 50, 50, parent, None, None, None,
        )
    };
    made.expect("Windows makes a window that is not shown")
}

fn gone(window: HWND) {
    // SAFETY: a window this thread made, destroyed once.
    unsafe { DestroyWindow(window) }.expect("the window is this thread's");
}

/// The mouse messages in the queue of `window`, each with its point.
fn told(window: HWND) -> Vec<(u32, isize)> {
    let mut messages = Vec::new();
    let mut message = MSG::default();
    // SAFETY: the pointer is to `message`, which the call fills.
    while unsafe {
        PeekMessageW(
            &raw mut message,
            Some(window),
            WM_MOUSEFIRST,
            WM_MOUSELAST,
            PM_REMOVE,
        )
    }
    .as_bool()
    {
        messages.push((message.message, message.lParam.0));
    }
    messages
}

const OFF: POINT = POINT {
    x: i16::MIN as i32,
    y: i16::MIN as i32,
};

#[test]
fn a_release_goes_to_the_window_the_button_went_down_in_when_it_has_left() {
    let (session, other) = (made(None), made(None));
    let inside = made(Some(session));
    let pressed = Cell::new((inside, maker(inside)));
    let place = POINT { x: 10, y: 12 };

    assert_eq!(post(session, (10, 12), DragPart::Move, &pressed), Ok(()));
    assert_eq!(told(inside), [(WM_MOUSEMOVE, screen(place))]);

    // SAFETY: both are windows of this thread's.
    unsafe { SetParent(inside, Some(other)) }.expect("the window moves to the other");
    let refused = post(session, (10, 12), DragPart::Move, &pressed);
    assert_eq!(
        refused.map_err(|error| error.code),
        Err(ErrorCode::StaleRef)
    );
    assert_eq!(told(inside), []);
    assert_eq!(post(session, (10, 12), DragPart::Release, &pressed), Ok(()));
    assert_eq!(told(inside), [(WM_LBUTTONUP, screen(place))]);
    assert_eq!(pressed.get(), Pressed::default());

    // One that is to drop nothing is told no point of a display. A window
    // that has left is not told of the way back.
    pressed.set((inside, maker(inside)));
    assert_eq!(post(session, (10, 12), DragPart::LetGo, &pressed), Ok(()));
    assert_eq!(told(inside), [(WM_LBUTTONUP, screen(OFF))]);
    assert_eq!(pressed.get(), Pressed::default());
    // An app can drop on what the last move was over.
    pressed.set((session, maker(session)));
    assert_eq!(post(session, (10, 12), DragPart::LetGo, &pressed), Ok(()));
    let back = (WM_MOUSEMOVE, screen(place));
    assert_eq!(told(session), [back, (WM_LBUTTONUP, screen(OFF))]);
    assert_eq!(pressed.get(), Pressed::default());
    gone(session);
    gone(other);
}

#[test]
fn the_button_goes_up_at_no_point_of_a_menu_that_opened() {
    let at = POINT { x: 10, y: 12 };
    let moved = (WM_MOUSEMOVE, LEFT_DOWN, screen(at));
    let nowhere = (WM_LBUTTONUP, 0, screen(OFF));
    for menu in [Menu::Itself, Menu::Over, Menu::Keys] {
        let refused = told_as(DragPart::Release, menu, at);
        assert_eq!(
            refused.map_err(|error| error.code),
            Err(ErrorCode::Refused),
            "{menu:?}"
        );
        let let_go = told_as(DragPart::LetGo, menu, at);
        assert_eq!(let_go, Ok(vec![moved, nowhere]), "{menu:?}");
        assert_eq!(told_as(DragPart::Move, menu, at), Ok(vec![moved]));
    }
    let up = (WM_LBUTTONUP, 0, screen(at));
    assert_eq!(told_as(DragPart::Release, Menu::Closed, at), Ok(vec![up]));
}

#[test]
fn a_window_that_a_dialog_has_disabled_takes_no_click() {
    let window = made(None);
    let refused = || {
        innermost(window, 0, 0)
            .expect_err("it is not shown")
            .message
    };
    assert!(!refused().contains("while a dialog"), "{}", refused());
    // SAFETY: a window of this thread's.
    let _ = unsafe { EnableWindow(window, false) };
    assert!(refused().contains("while a dialog"), "{}", refused());
    gone(window);
}

/// Every post but the end of a drag that a press is owed.
#[test]
fn nothing_is_posted_to_a_window_that_is_no_longer_the_listed_one() {
    // SAFETY: the call takes values, and this thread uses COM until it ends.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    let window = made(None);
    let unlisted = || Error::new(ErrorCode::StaleRef, "no longer listed");
    let post = |what: &Posted| {
        let pressed = Cell::new((window, maker(window)));
        super::post(&reader, window, Err(unlisted()), what, &pressed)
    };
    let (x, y, to) = (0, 0, ElementHandle(1));
    let drag = |part| Posted::Drag { x, y, part };
    let (button, double) = (Button::Left, false);
    let (direction, amount) = (Direction::Down, 1);
    for what in [
        Posted::Click {
            x,
            y,
            button,
            double,
        },
        Posted::Wheel {
            x,
            y,
            direction,
            amount,
        },
        Posted::Text {
            to,
            text: "a".to_owned(),
        },
        Posted::Key {
            to,
            key: Key::Named(NamedKey::Down),
        },
        drag(DragPart::Press),
        drag(DragPart::Move),
    ] {
        assert_eq!(post(&what), Err(unlisted()), "{what:?}");
        assert_eq!(told(window), [], "{what:?}");
    }
    for (part, messages) in [(DragPart::Release, 1), (DragPart::LetGo, 2)] {
        assert_eq!(post(&drag(part)), Ok(()), "{part:?}");
        assert_eq!(told(window).len(), messages, "{part:?}");
    }
    gone(window);
}
