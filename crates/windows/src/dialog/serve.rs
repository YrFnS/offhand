//! What the question's window and its parts do with a message: as good as
//! nothing.
//!
//! Windows' own handling of a message can move, size, minimise or hide a
//! window, open a menu of it, and for some of that it runs a loop of its
//! own inside the call: one that takes the mouse, puts the pointer of the
//! whole session on the window in another shape, and does not come back
//! while it runs. Any program may post or send such a message. So Windows
//! is handed only the messages on a short list (`passes`), which make,
//! draw, read and end a window. Every other message is answered with
//! nothing done, whoever sent it and whatever it asks for.
//!
//! The parts, which are text controls of Windows, have a procedure of
//! Windows' own, so the same list is put in front of it.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, HTCLIENT, MA_NOACTIVATE, WM_CLOSE, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_ENDSESSION, WM_ERASEBKGND, WM_GETOBJECT, WM_GETTEXT, WM_GETTEXTLENGTH, WM_MOUSEACTIVATE,
    WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST, WM_NCPAINT, WM_PAINT,
    WM_PRINT, WM_PRINTCLIENT, WM_QUERYENDSESSION, WM_SYNCPAINT,
};

/// Whether Windows' own handling of `message` is used, by the question's
/// window or, with `part`, by one of the text controls in it.
pub(crate) const fn passes(message: u32, part: bool) -> bool {
    // A wildcard is right here: the values are the OS's, not our enum.
    match message {
        // Both are unmade, drawn and read by it.
        WM_DESTROY | WM_NCDESTROY | WM_NCCALCSIZE | WM_NCPAINT | WM_ERASEBKGND | WM_PAINT
        | WM_SYNCPAINT | WM_PRINT | WM_PRINTCLIENT | WM_GETTEXT | WM_GETTEXTLENGTH => true,
        // A part says that a click on it is one on the window, and is read
        // by a screen reader.
        WM_NCHITTEST | WM_GETOBJECT => part,
        // The window is made and closed, gives its parts their colours,
        // has its frame drawn, and lets the person sign out.
        WM_NCCREATE | WM_CLOSE | WM_CTLCOLORSTATIC | WM_NCACTIVATE | WM_QUERYENDSESSION
        | WM_ENDSESSION => !part,
        _ => false,
    }
}

/// The answer to `message` that is given without Windows, or none for one
/// that `passes`. A click activates nothing; every place in the window is
/// its inside, so it has no edge or bar for Windows to act on.
pub(crate) const fn answer(message: u32, part: bool) -> Option<isize> {
    // A wildcard is right here: the values are the OS's, not our enum.
    match message {
        WM_MOUSEACTIVATE => Some(MA_NOACTIVATE as isize),
        WM_NCHITTEST if !part => Some(HTCLIENT as isize),
        _ if passes(message, part) => None,
        _ => Some(0),
    }
}

/// The procedure of the question's window.
pub(super) unsafe extern "system" fn serve(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    match answer(message, false) {
        Some(answer) => LRESULT(answer),
        // SAFETY: the arguments are the ones Windows called this with.
        None => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

/// What stands in front of the procedure of a part.
unsafe extern "system" fn serve_part(
    part: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        // SAFETY: the part is this thread's own, which Windows is calling
        // for, and this is the procedure and number it was guarded with.
        _ = unsafe { RemoveWindowSubclass(part, Some(serve_part), id) };
    }
    match answer(message, true) {
        Some(answer) => LRESULT(answer),
        // SAFETY: the arguments are the ones Windows called this with.
        None => unsafe { DefSubclassProc(part, message, w, l) },
    }
}

/// Puts the list in front of the procedure of `part`, a control this
/// thread made. No when Windows will not.
pub(super) fn guard(part: HWND) -> bool {
    // SAFETY: the part is this thread's own, and the procedure lives as
    // long as the program.
    unsafe { SetWindowSubclass(part, Some(serve_part), 1, 0) }.as_bool()
}
