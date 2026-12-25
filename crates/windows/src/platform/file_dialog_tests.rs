//! Which dialog asks for a file, and what it is sent, with windows this test
//! makes and never shows: a dialog with the numbers of the real one. What
//! the real one does with it is not shown here.

use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CBS_DROPDOWN, CreateWindowExW, DefWindowProcW, DestroyWindow, HMENU, IDOK, MSG, PM_REMOVE,
    PeekMessageW, RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COMMAND, WNDCLASSW, WS_CHILD,
    WS_POPUP,
};
use windows::core::{PCWSTR, w};

use super::file_dialog::{field, name};

/// A hidden window of this thread. `id` is its number in `parent`.
fn made(class: PCWSTR, style: u32, parent: Option<HWND>, id: i32) -> HWND {
    let kind = if parent.is_some() { WS_CHILD } else { WS_POPUP };
    let id = parent.is_some().then_some(HMENU(id as isize as *mut _));
    // SAFETY: the class is a static string, `parent` is a window of this
    // thread, and no pointer outlives the call.
    let made = unsafe {
        let (more, style) = (WINDOW_EX_STYLE(0), kind | WINDOW_STYLE(style));
        CreateWindowExW(
            more, class, None, style, 0, 0, 200, 100, parent, id, None, None,
        )
    };
    made.expect("Windows makes the window")
}

/// A dialog whose field for a name has the number `id`. `new` gives it what
/// the look since Vista has.
fn dialog(id: i32, new: bool) -> HWND {
    unsafe extern "system" fn plain(
        at: HWND,
        message: u32,
        w: WPARAM,
        l: LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        // SAFETY: Windows calls this with the arguments of one message.
        unsafe { DefWindowProcW(at, message, w, l) }
    }
    let views = w!("DUIViewWndClassName");
    let class = WNDCLASSW {
        lpfnWndProc: Some(plain),
        lpszClassName: views,
        ..WNDCLASSW::default()
    };
    // SAFETY: the class outlives the call, and its name the program. A second
    // test that registers it again is told no, and the first holds.
    _ = unsafe { RegisterClassW(&raw const class) };
    let dialog = made(w!("#32770"), 0, None, 0);
    if new {
        made(views, 0, Some(dialog), 0);
    }
    made(w!("COMBOBOX"), CBS_DROPDOWN as u32, Some(dialog), id);
    made(w!("BUTTON"), 0, Some(dialog), IDOK.0);
    dialog
}

fn gone(window: HWND) {
    // SAFETY: the window is this thread's.
    unsafe { DestroyWindow(window) }.expect("it closes");
}

#[test]
fn only_a_dialog_that_opens_a_file_has_the_field() {
    for (id, new, asks) in [
        (1148, true, true),
        (1148, false, false),
        (1001, true, false),
        (1152, true, false),
    ] {
        let dialog = dialog(id, new);
        assert_eq!(field(dialog).is_some(), asks, "{id} {new}");
        gone(dialog);
    }
    let other = made(w!("STATIC"), 0, None, 0);
    made(w!("COMBOBOX"), CBS_DROPDOWN as u32, Some(other), 1148);
    assert!(field(other).is_none(), "no dialog");
    gone(other);
    assert!(field(HWND::default()).is_none());
}

#[test]
fn the_field_is_given_the_path_and_the_dialog_its_button() {
    let dialog = dialog(1148, true);
    let into = field(dialog).expect("the field");
    let path = r"C:\Users\Sam\a file, äم.txt";
    let named = name(dialog, into, path, Duration::from_secs(5));
    assert_eq!(named, Ok(true));
    let held = crate::classic::Control::new(into, Duration::from_secs(5)).text(100);
    assert_eq!(held.as_deref(), Ok(path));
    let mut told = MSG::default();
    // SAFETY: the message is written into `told`, which outlives the call.
    let one = unsafe {
        PeekMessageW(
            &raw mut told,
            Some(dialog),
            WM_COMMAND,
            WM_COMMAND,
            PM_REMOVE,
        )
    };
    assert!(one.as_bool(), "the dialog is told");
    assert_eq!((told.wParam.0, told.lParam.0 != 0), (IDOK.0 as usize, true));
    gone(dialog);
    assert!(name(dialog, into, path, Duration::from_secs(5)).is_err());
}
