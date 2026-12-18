//! What keeps the watch window out of the person's way and out of every
//! list of windows to act on. The window itself is made in the proof tests
//! of `tests/own_watch.rs`, which are run by hand.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    HTTRANSPARENT, MA_NOACTIVATE, WM_CLOSE, WM_MOUSEACTIVATE, WM_NCHITTEST, WS_EX_APPWINDOW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

use super::view::{seen, serve, style};
use crate::window_list::in_switcher;

/// What the watch window's procedure answers a message for no window.
fn answer(message: u32) -> LRESULT {
    // SAFETY: the procedure answers these three messages itself and
    // touches no window for them, so the handle of none is enough.
    unsafe { serve(HWND::default(), message, WPARAM(0), LPARAM(0)) }
}

#[test]
fn a_click_that_reached_it_would_neither_activate_it_nor_stay_with_it() {
    // Asked whether a click activates it: no, and the click goes on.
    assert_eq!(answer(WM_MOUSEACTIVATE), LRESULT(MA_NOACTIVATE as isize));
    // Asked what part of it is under the mouse: none, look under it.
    assert_eq!(answer(WM_NCHITTEST), LRESULT(HTTRANSPARENT as isize));
    // Asked to close: it has dealt with that, by doing nothing.
    assert_eq!(answer(WM_CLOSE), LRESULT(0));
}

#[test]
fn the_person_is_shown_the_desktop_only_by_a_served_window_that_is_there_to_be_seen() {
    assert!(seen(true, true, true, false, true));
    // One thing wrong is enough: a thread that ended or panicked, a window
    // that is gone, hidden, minimised, or on no display.
    for wrong in 0..5 {
        let right = |thing: usize| thing != wrong;
        let answer = seen(right(0), right(1), right(2), !right(3), right(4));
        assert!(!answer, "wrong thing {wrong}");
    }
    assert!(!seen(false, false, false, true, false));
}

#[test]
fn it_is_never_activated_and_see_through_to_the_mouse_whatever_the_setting() {
    for on_top in [true, false] {
        let style = style(on_top);
        assert!(style.contains(WS_EX_NOACTIVATE), "it could be activated");
        // The two that together pass every click to what is under it.
        assert!(style.contains(WS_EX_LAYERED | WS_EX_TRANSPARENT));
        assert!(!style.contains(WS_EX_APPWINDOW));
        assert_eq!(style.contains(WS_EX_TOPMOST), on_top);
    }
}

/// `windows` leaves out every window of offhand's by its process. This
/// holds the second reason, which needs no process: a listing by a
/// program of another name leaves the watch window out as well.
#[test]
fn no_list_of_windows_to_switch_to_or_act_on_holds_it() {
    for on_top in [true, false] {
        let style = style(on_top);
        assert!(style.contains(WS_EX_TOOLWINDOW));
        assert!(!in_switcher(style, false), "the task switcher offers it");
    }
}
