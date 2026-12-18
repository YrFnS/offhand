use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetDesktopWindow, WINDOW_EX_STYLE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use crate::listed::Seen;
use crate::window_list::{in_switcher, maker};

const PLAIN: WINDOW_EX_STYLE = WINDOW_EX_STYLE(0);

#[test]
fn a_plain_unowned_window_is_in_the_switcher() {
    assert!(in_switcher(PLAIN, false));
}

#[test]
fn owned_tool_and_no_activate_windows_are_left_out() {
    assert!(!in_switcher(PLAIN, true));
    assert!(!in_switcher(WS_EX_TOOLWINDOW, false));
    assert!(!in_switcher(WS_EX_NOACTIVATE, false));
}

#[test]
fn an_app_window_is_in_the_switcher_whatever_else_it_is() {
    assert!(in_switcher(WS_EX_APPWINDOW, true));
    assert!(in_switcher(WS_EX_APPWINDOW | WS_EX_TOOLWINDOW, false));
    assert!(in_switcher(WS_EX_APPWINDOW | WS_EX_NOACTIVATE, true));
}

#[test]
fn the_desktop_and_no_window_at_all_are_not_ours() {
    // SAFETY: the call takes no argument.
    let desktop = unsafe { GetDesktopWindow() };
    assert!(!desktop.is_invalid());
    assert!(!maker(desktop).ours(), "the desktop belongs to Windows");
    assert!(!maker(HWND::default()).ours());
}

#[test]
fn no_window_at_all_is_seen_as_gone() {
    assert_eq!(maker(HWND::default()).seen(), Seen::Gone);
}
