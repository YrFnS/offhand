//! The styles the question's window is made with, and how its text is
//! measured. The one window made here is never shown.

use windows::Win32::Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject, HFONT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

use super::window::{CLASS, EX_STYLE, class, measure};

#[test]
fn the_window_is_above_the_others_is_never_activated_and_is_in_no_switcher() {
    for style in [WS_EX_TOPMOST, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW] {
        assert!(EX_STYLE.contains(style), "{style:?}");
    }
    assert!(!EX_STYLE.contains(WS_EX_APPWINDOW));
    assert!(!crate::window_list::in_switcher(EX_STYLE, false));
}

#[test]
fn a_text_that_windows_does_not_measure_has_no_size() {
    class().expect("Windows registers the question's class");
    let none = WINDOW_EX_STYLE(0);
    // SAFETY: the class is registered just above and the title is a
    // constant; every other argument is a value or none. The font is
    // Windows' own, which nothing frees.
    let (made, font) = unsafe {
        let made = CreateWindowExW(
            none,
            CLASS,
            w!("offhand"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        );
        (
            made.expect("a window that is never shown"),
            HFONT(GetStockObject(DEFAULT_GUI_FONT).0),
        )
    };
    let (line, (across, down)) = measure(made, font, "one\ntwo", 2000).expect("it is measured");
    assert!(
        line > 0 && across > 0 && down >= 2 * line,
        "{line} {across} {down}"
    );
    let (_, (_, empty)) = measure(made, font, "", 2000).expect("no text is measured too");
    assert!(empty >= line, "it has the height of a line");
    assert_eq!(
        measure(made, HFONT::default(), "one", 2000),
        None,
        "no font"
    );
    // SAFETY: this thread made the window just above.
    unsafe { DestroyWindow(made) }.expect("it is there");
    assert_eq!(
        measure(made, font, "one", 2000),
        None,
        "no window to draw in"
    );
}
