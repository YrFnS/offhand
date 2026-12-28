//! Which messages the question's window and its parts hand to Windows. No
//! window is made. What Windows does with the others is in `held_tests`.

use windows::Win32::UI::WindowsAndMessaging::{
    HTCLIENT, MA_NOACTIVATE, WM_CAPTURECHANGED, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU,
    WM_ENTERMENULOOP, WM_ENTERSIZEMOVE, WM_GETOBJECT, WM_HSCROLL, WM_INITMENU, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCCREATE, WM_NCHITTEST,
    WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCMOUSEMOVE, WM_NCRBUTTONDOWN, WM_NCRBUTTONUP,
    WM_NCXBUTTONDBLCLK, WM_PAINT, WM_SETCURSOR, WM_SETFONT, WM_SETTEXT, WM_SHOWWINDOW, WM_SIZE,
    WM_SYSCHAR, WM_SYSCOMMAND, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WM_USER, WM_VSCROLL,
    WM_WINDOWPOSCHANGING,
};

use super::serve::{answer, passes};

#[test]
fn what_would_move_size_hide_or_hold_the_window_is_answered_with_nothing_done() {
    let asks = [
        // By its menu, and by a press on a title bar, an edge or a button.
        WM_SYSCOMMAND,
        WM_NCLBUTTONDOWN,
        WM_NCLBUTTONDBLCLK,
        WM_NCRBUTTONDOWN,
        WM_NCRBUTTONUP,
        WM_CONTEXTMENU,
        WM_INITMENU,
        WM_ENTERMENULOOP,
        WM_ENTERSIZEMOVE,
        // By the keys that open a menu.
        WM_SYSKEYDOWN,
        WM_SYSKEYUP,
        WM_SYSCHAR,
        WM_KEYDOWN,
        // What hides it, puts it elsewhere, renames it or changes its text.
        WM_SHOWWINDOW,
        WM_WINDOWPOSCHANGING,
        WM_SIZE,
        WM_SETTEXT,
        WM_SETFONT,
        // What changes the pointer or takes the mouse.
        WM_SETCURSOR,
        WM_CAPTURECHANGED,
        WM_HSCROLL,
        WM_VSCROLL,
        // A click, a timer, a button's word and a message of a program's own.
        WM_LBUTTONDOWN,
        WM_LBUTTONUP,
        WM_MOUSEMOVE,
        WM_TIMER,
        WM_COMMAND,
        WM_USER,
        0xC000,
    ];
    for part in [false, true] {
        for message in asks.into_iter().chain(WM_NCMOUSEMOVE..=WM_NCXBUTTONDBLCLK) {
            assert_eq!(answer(message, part), Some(0), "{message:#x}, part: {part}");
        }
        let no = Some(MA_NOACTIVATE as isize);
        assert_eq!(
            answer(WM_MOUSEACTIVATE, part),
            no,
            "a click activates nothing"
        );
    }
    // The window has no edge or bar: every place in it is its inside. A
    // part lets a click through to the window.
    assert_eq!(answer(WM_NCHITTEST, false), Some(HTCLIENT as isize));
    assert_eq!(answer(WM_NCHITTEST, true), None);
}

#[test]
fn windows_is_handed_a_few_messages_and_a_request_to_close_only_for_the_window() {
    for part in [false, true] {
        assert_eq!(answer(WM_PAINT, part), None, "it is drawn");
        let handed = (0..=0xFFFF)
            .filter(|&message| passes(message, part))
            .count();
        assert_eq!(handed, if part { 13 } else { 17 }, "part: {part}");
    }
    assert!(passes(WM_CLOSE, false), "closing the window is a no");
    assert!(!passes(WM_CLOSE, true), "a button is not closed");
    assert!(passes(WM_NCCREATE, false) && !passes(WM_NCCREATE, true));
    assert!(
        passes(WM_GETOBJECT, true),
        "a screen reader reads the parts"
    );
}
