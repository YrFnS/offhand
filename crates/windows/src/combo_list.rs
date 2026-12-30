//! The list a combo box drops down. It is a window of its own on the
//! desktop, which neither its parent nor its owner leads back from: the
//! combo box says which list is its own.
//!
//! Windows says itself which lists are open, so while none is no app is
//! asked. Whose an open one is takes a message to the app for each window
//! in it, one at a time and for `wait` at most (`Control::list`).
//! `GetComboBoxInfo` sends the same message to a combo box of version 6 of
//! the controls and waits for its app without end: 12.8 s for one that hung.
//!
//! `RealGetWindowClass` calls the list of a combo box of version 5 of the
//! controls a list box, as any other. Its own class is that of version 6.

use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::{BOOL, Result};

use crate::classic::Control;
use crate::window_list;

/// Whether the class of `window` is that of such a list.
fn is_list(window: HWND) -> bool {
    let mut class = [0_u16; 32];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetClassNameW(window, &mut class) } as usize;
    String::from_utf16_lossy(&class[..length]) == "ComboLBox"
}

/// The thread that made `window`.
fn thread(window: HWND) -> u32 {
    // SAFETY: a handle that names no window makes the call return 0.
    unsafe { GetWindowThreadProcessId(window, None) }
}

/// Each open list of the app that made `window`, as the combo box and its
/// list, on the desktop of the calling thread. The lists of other apps are
/// passed over before their app is asked, so that none of them is waited
/// for. Fails when the thread of `window` itself does not answer.
pub(crate) fn open(window: HWND, wait: Duration) -> Result<Vec<(HWND, HWND)>> {
    let app = window_list::process(window);
    let mut open = Vec::new();
    for list in window_list::top_level(None).unwrap_or_default() {
        // SAFETY: a handle that names no window makes the call return false.
        let is_open = unsafe { IsWindowVisible(list) }.as_bool() && is_list(list);
        if !is_open || window_list::process(list) != app {
            continue;
        }
        match of(list, wait) {
            Ok(Some(combo)) => open.push((combo, list)),
            Err(error) if thread(list) == thread(window) => return Err(error),
            Ok(None) | Err(_) => {}
        }
    }
    Ok(open)
}

/// The combo box whose list is `list`, which the thread of its combo box
/// made. Fails as soon as that thread leaves one message unanswered.
pub(crate) fn of(list: HWND, wait: Duration) -> Result<Option<HWND>> {
    if !is_list(list) {
        return Ok(None);
    }
    let made_by = thread(list);
    for window in window_list::top_level(None).unwrap_or_default() {
        if thread(window) != made_by {
            continue;
        }
        for child in below(window) {
            if Control::new(child, wait).list()? == Some(list) {
                return Ok(Some(child));
            }
        }
    }
    Ok(None)
}

/// Every window inside `window`.
pub(crate) fn below(window: HWND) -> Vec<HWND> {
    unsafe extern "system" fn collect(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the pointer `below` gave `EnumChildWindows`,
        // which calls back only on that thread and before it returns.
        let found = unsafe { &mut *(found.0 as *mut Vec<HWND>) };
        found.push(window);
        true.into()
    }

    let mut found: Vec<HWND> = Vec::new();
    let into = LPARAM(&raw mut found as isize);
    // SAFETY: `collect` turns the parameter back into `found`, which
    // outlives the call.
    _ = unsafe { EnumChildWindows(Some(window), Some(collect), into) };
    found
}
