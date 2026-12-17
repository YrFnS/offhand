use windows::Win32::UI::WindowsAndMessaging::{
    WINDOW_EX_STYLE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use crate::window_list::in_switcher;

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
