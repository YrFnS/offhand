use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetDesktopWindow, WINDOW_EX_STYLE, WS_EX_APPWINDOW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{HSTRING, w};

use crate::listed::Seen;
use crate::window_list::{in_switcher, maker, title};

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

#[test]
fn a_long_title_is_read_to_its_end() {
    for length in [0, 5, 511, 512, 513, 5000] {
        let named = "t".repeat(length) + "é end";
        let text = HSTRING::from(named.as_str());
        // SAFETY: both strings end in a zero and outlive the call, and every
        // other argument is a value or none.
        let made = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                &text,
                WS_POPUP,
                0,
                0,
                90,
                30,
                None,
                None,
                None,
                None,
            )
        };
        let window = made.expect("Windows makes a window that is never shown");
        let read = title(window);
        // SAFETY: the window is this thread's own.
        _ = unsafe { DestroyWindow(window) };
        assert_eq!(read, named, "{length}");
    }
    assert_eq!(title(HWND::default()), "");
}
