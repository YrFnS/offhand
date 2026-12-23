//! The list a combo box drops down. It is a window of its own on the
//! desktop, which neither its parent nor its owner leads back from: the
//! combo box says which list is its own. Windows says all of this here, and
//! no app is asked, so one that hangs holds nothing up.
//!
//! `RealGetWindowClass` calls the list of a combo box of version 5 of the
//! controls a list box, as any other. Its own class is that of version 6.

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Controls::{COMBOBOXINFO, GetComboBoxInfo};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::BOOL;

use crate::window_list;

/// Whether the class of `window` is that of such a list.
fn is_list(window: HWND) -> bool {
    let mut class = [0_u16; 32];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetClassNameW(window, &mut class) } as usize;
    String::from_utf16_lossy(&class[..length]) == "ComboLBox"
}

/// Each open list of the app that made `window`, as the combo box and its
/// list, on the desktop of the calling thread.
pub(crate) fn open(window: HWND) -> Vec<(HWND, HWND)> {
    let app = window_list::process(window);
    let mut lists = window_list::top_level(None).unwrap_or_default();
    lists.retain(|&list| {
        // SAFETY: a handle that names no window makes the call return false.
        unsafe { IsWindowVisible(list) }.as_bool()
            && window_list::process(list) == app
            && is_list(list)
    });
    let with_its_combo = lists.into_iter().map(|list| (of(list), list));
    with_its_combo
        .filter_map(|(combo, list)| Some((combo?, list)))
        .collect()
}

/// The combo box whose list is `list`, which the thread of its combo box
/// made.
pub(crate) fn of(list: HWND) -> Option<HWND> {
    /// The list, and its combo box once it is found.
    struct Sought(HWND, Option<HWND>);

    unsafe extern "system" fn look(window: HWND, sought: LPARAM) -> BOOL {
        // SAFETY: `sought` is the pointer `of` gave `EnumChildWindows`,
        // which calls back only on that thread and before it returns.
        let sought = unsafe { &mut *(sought.0 as *mut Sought) };
        let mut info = COMBOBOXINFO {
            cbSize: size_of::<COMBOBOXINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: the pointer is to `info`, which says its own size; a
        // window that is no combo box makes the call fail.
        let is_combo = unsafe { GetComboBoxInfo(window, &raw mut info) }.is_ok();
        if is_combo && info.hwndList == sought.0 {
            sought.1 = Some(window);
        }
        sought.1.is_none().into()
    }

    // SAFETY: a handle that names no window makes the call return 0.
    let thread = |window| unsafe { GetWindowThreadProcessId(window, None) };
    let made_by = thread(list);
    let mut sought = Sought(list, None);
    for window in window_list::top_level(None).ok()? {
        if thread(window) == made_by && sought.1.is_none() {
            let into = LPARAM(&raw mut sought as isize);
            // SAFETY: `look` turns the parameter back into `sought`, which
            // outlives the call.
            _ = unsafe { EnumChildWindows(Some(window), Some(look), into) };
        }
    }
    sought.1
}
