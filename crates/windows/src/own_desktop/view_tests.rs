//! What keeps the watch window out of the person's way and out of every
//! list of windows to act on. The window itself is made in the proof tests
//! of `tests/own_watch.rs`, which are run by hand.

use windows::Win32::UI::WindowsAndMessaging::{
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT,
};

use super::view::style;
use crate::window_list::in_switcher;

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
