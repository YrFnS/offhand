//! The styles the question's window is made with. No window is made.

use windows::Win32::UI::WindowsAndMessaging::{
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

use super::window::EX_STYLE;

#[test]
fn the_window_is_above_the_others_is_never_activated_and_is_in_no_switcher() {
    for style in [WS_EX_TOPMOST, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW] {
        assert!(EX_STYLE.contains(style), "{style:?}");
    }
    assert!(!EX_STYLE.contains(WS_EX_APPWINDOW));
    assert!(!crate::window_list::in_switcher(EX_STYLE, false));
}
