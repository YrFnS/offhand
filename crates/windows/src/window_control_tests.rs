//! What Windows is asked for each change of a window, as it is laid out:
//! no test here asks Windows for one. The flag and command numbers are the
//! ones in Microsoft's documentation of `SetWindowPos` and `ShowWindow`.

use std::time::Duration;

use offhand_core::actions::WindowChange;
use offhand_core::error::ErrorCode;
use offhand_core::perception::Bounds;
use offhand_core::platform::{InputKey, Modifier, Placed, WindowState};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{KEYEVENTF_KEYUP, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::{SET_WINDOW_POS_FLAGS, SHOW_WINDOW_CMD};

use crate::input::{keyboard, stroke};
use crate::person::MARK;
use crate::window_control::{Request, arrange, read, request};

const NOSIZE: u32 = 0x1;
const NOMOVE: u32 = 0x2;
const NOZORDER: u32 = 0x4;
const NOACTIVATE: u32 = 0x10;
const NOOWNERZORDER: u32 = 0x200;
const ASYNC: u32 = 0x4000;
/// What every move and resize carries: no wait on the app, no activation
/// and no change of the window's place among the others.
const QUIET: u32 = ASYNC | NOACTIVATE | NOZORDER | NOOWNERZORDER;

const SHOW_NO_ACTIVATE: i32 = 4;
const MINIMIZE: i32 = 6;
const SHOW_MIN_NO_ACTIVE: i32 = 7;
const MAXIMIZE: i32 = 3;

const MOVE: WindowChange = WindowChange::Move { x: -40, y: 80 };
const RESIZE: WindowChange = WindowChange::Resize {
    width: 900,
    height: 600,
};

fn window(state: WindowState, front: bool) -> Placed {
    Placed {
        state,
        bounds: Bounds {
            x: 10,
            y: 20,
            width: 300,
            height: 200,
        },
        front,
    }
}

fn show(command: i32) -> Option<Request> {
    Some(Request::Show(SHOW_WINDOW_CMD(command)))
}

#[test]
fn a_move_and_a_resize_wait_on_no_app_and_activate_nothing() {
    for front in [false, true] {
        let normal = window(WindowState::Normal, front);
        let moved = Request::Place {
            at: (-40, 80),
            size: (0, 0),
            flags: SET_WINDOW_POS_FLAGS(QUIET | NOSIZE),
        };
        assert_eq!(request(MOVE, &normal), Some(moved));
        let resized = Request::Place {
            at: (0, 0),
            size: (900, 600),
            flags: SET_WINDOW_POS_FLAGS(QUIET | NOMOVE),
        };
        assert_eq!(request(RESIZE, &normal), Some(resized));
    }
}

#[test]
fn a_minimized_or_maximized_window_is_neither_moved_nor_resized() {
    for state in [WindowState::Minimized, WindowState::Maximized] {
        for front in [false, true] {
            assert_eq!(request(MOVE, &window(state, front)), None, "{state:?}");
            assert_eq!(request(RESIZE, &window(state, front)), None, "{state:?}");
        }
    }
}

#[test]
fn a_window_behind_is_minimized_and_restored_without_being_activated() {
    let behind = |state| window(state, false);
    let normal = behind(WindowState::Normal);
    assert_eq!(
        request(WindowChange::Minimize, &normal),
        show(SHOW_MIN_NO_ACTIVE)
    );
    for state in [WindowState::Minimized, WindowState::Maximized] {
        let restored = request(WindowChange::Restore, &behind(state));
        assert_eq!(restored, show(SHOW_NO_ACTIVATE), "{state:?}");
    }
    assert_eq!(request(WindowChange::Maximize, &normal), show(MAXIMIZE));
    let minimized = behind(WindowState::Minimized);
    assert_eq!(request(WindowChange::Maximize, &minimized), show(MAXIMIZE));
}

/// A minimized window that stayed the one in front would take the keys the
/// person types, unseen.
#[test]
fn the_window_in_front_hands_the_front_on_when_it_is_minimized() {
    for state in [WindowState::Normal, WindowState::Maximized] {
        let asked = request(WindowChange::Minimize, &window(state, true));
        assert_eq!(asked, show(MINIMIZE), "{state:?}");
    }
}

#[test]
fn a_window_that_already_is_as_asked_is_asked_nothing() {
    for front in [false, true] {
        let placed = |state| window(state, front);
        let minimized = placed(WindowState::Minimized);
        assert_eq!(request(WindowChange::Minimize, &minimized), None);
        let maximized = placed(WindowState::Maximized);
        assert_eq!(request(WindowChange::Maximize, &maximized), None);
        let normal = placed(WindowState::Normal);
        assert_eq!(request(WindowChange::Restore, &normal), None);
    }
}

#[test]
fn the_front_is_asked_only_for_a_window_that_shows_and_is_not_there() {
    for state in [WindowState::Normal, WindowState::Maximized] {
        let behind = request(WindowChange::Front, &window(state, false));
        assert_eq!(behind, Some(Request::Front), "{state:?}");
        assert_eq!(request(WindowChange::Front, &window(state, true)), None);
    }
    let minimized = window(WindowState::Minimized, false);
    assert_eq!(request(WindowChange::Front, &minimized), None);
}

/// The handle names no window, so the look asks Windows about nothing, and
/// the refusal comes before any request.
#[test]
fn no_window_is_brought_to_the_front_on_a_desktop_of_offhands_own() {
    let none = HWND::default();
    let wait = Duration::ZERO;
    let refused = arrange(none, Some(WindowChange::Front), true, wait);
    let refused = refused.expect_err("nothing is in front there");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("the agent's own"), "{refused}");

    let looked = arrange(none, None, true, wait).expect("a look asks for nothing");
    assert_eq!(looked, read(none));
    assert_eq!((looked.state, looked.front), (WindowState::Normal, false));
    assert_eq!((looked.bounds.width, looked.bounds.height), (0, 0));
}

/// The key core presses before it asks for the front a second time goes
/// out as drive mode's keys do: marked as offhand's own, so the watch for
/// the person's input does not take it for theirs, and with its release.
#[test]
fn the_key_pressed_for_the_front_is_marked_as_offhands_own_and_released() {
    let ctrl = InputKey::Modifier(Modifier::Ctrl);
    let press = keyboard(stroke(ctrl, false).expect("Ctrl has a key code"));
    let release = keyboard(stroke(ctrl, true).expect("Ctrl has a key code"));
    // SAFETY: `keyboard` filled the keyboard half of each union.
    let (press, release) = unsafe { (press.Anonymous.ki, release.Anonymous.ki) };
    for event in [press, release] {
        assert_eq!(event.dwExtraInfo, MARK);
        assert_eq!(event.wVk, VK_CONTROL);
    }
    assert!(!press.dwFlags.contains(KEYEVENTF_KEYUP));
    assert!(release.dwFlags.contains(KEYEVENTF_KEYUP));
}
