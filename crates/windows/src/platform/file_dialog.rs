//! The common file dialog of Windows, told from every other, and named a file.
//!
//! It is a dialog (`#32770`) whose owners lead to the window. With the look it
//! has had since Vista it holds a `DUIViewWndClassName`, and the one that opens
//! a file has its field for the name in the combo box 1148. The one that saves
//! has it at 1001, and the one that picks a folder at 1152, and neither is
//! told here: this hands a file over, and never writes over one. One of the
//! look before that has 1148 in both, so it is not told either.
//!
//! These numbers are those of other people's scripts and of dlgs.h (`cmb13`
//! is 1148), not of a promise of Microsoft's. Where they do not hold, no dialog
//! is told and nothing is done.
//!
//! The file is named by a message to the field and one to the dialog, as its
//! button sends it. So no key and no click is posted, and it can stay behind.
//! A browser may show the dialog from another process of its own, so it need
//! not be one of the windows `owned` names.

use std::result;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::WindowHandle;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GW_CHILD, GetClassNameW, GetDlgItem, GetWindow, IDOK, PostMessageW, WM_COMMAND,
};
use windows::core::{Result, w};

use super::owned::{above, leads};
use super::{WindowsPlatform, number, unlisted};
use crate::classic::Control;
use crate::window_list;

/// The combo box of the dialog that opens a file, where its name goes.
const NAME: i32 = 1148;
/// How many windows below that combo box its field is looked for.
const DEEP: usize = 3;

fn class(window: HWND) -> String {
    let mut class = [0_u16; 64];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetClassNameW(window, &mut class) };
    String::from_utf16_lossy(&class[..usize::try_from(length).unwrap_or(0)])
}

/// The field for the name in `dialog`, if that is one that opens a file.
pub(super) fn field(dialog: HWND) -> Option<HWND> {
    if class(dialog) != "#32770" {
        return None;
    }
    // SAFETY: both calls take the handle by value, and a string that lives as
    // long as the program; a handle that names no window makes them fail.
    let (new, name) = unsafe {
        let new = FindWindowExW(Some(dialog), None, w!("DUIViewWndClassName"), None);
        (new, GetDlgItem(Some(dialog), NAME))
    };
    new.ok()?;
    let mut at = name.ok()?;
    for _ in 0..DEEP {
        if class(at) == "Edit" {
            return Some(at);
        }
        // SAFETY: a handle that names no window makes the call fail.
        at = unsafe { GetWindow(at, GW_CHILD) }.ok()?;
    }
    None
}

/// Names `path` in the `field` of `dialog` and presses its button. False,
/// with nothing pressed, where the field then holds something else.
pub(super) fn name(dialog: HWND, field: HWND, path: &str, wait: Duration) -> Result<bool> {
    let into = Control::new(field, wait);
    into.write(path)?;
    // One unit more than the path has, so that a longer text differs.
    if into.text(path.encode_utf16().count() + 1)? != path {
        return Ok(false);
    }
    // SAFETY: a handle that names no window makes the calls fail, and the
    // message holds numbers alone. It is posted, since the dialog may ask
    // something before it closes.
    unsafe {
        let button = GetDlgItem(Some(dialog), IDOK.0)?;
        // The upper half says that a button was clicked, by a 0.
        let what = WPARAM(IDOK.0 as usize);
        PostMessageW(Some(dialog), WM_COMMAND, what, LPARAM(button.0 as isize))?;
    }
    Ok(true)
}

impl WindowsPlatform {
    /// What `Platform::file_dialog` does.
    pub(super) fn chooser(
        &mut self,
        window: HWND,
        named: Option<&str>,
    ) -> result::Result<Option<WindowHandle>, Error> {
        self.admit(window)?;
        let all = window_list::top_level(self.listed_desktop());
        let all = all.map_err(|error| unlisted(&error))?;
        let its = |at: &HWND| *at == window || leads(*at, window, above);
        let shown = |at: &HWND| window_list::shown(*at);
        let mut its = all.into_iter().filter(|at| shown(at) && its(at));
        let Some((dialog, field)) = its.find_map(|at| Some((at, field(at)?))) else {
            return Ok(None);
        };
        let Some(path) = named else {
            return Ok(Some(WindowHandle(number(dialog))));
        };
        self.before_acting();
        let refused = |why| Err(Error::new(ErrorCode::Refused, why));
        // SAFETY: the call takes the handle by value.
        if !unsafe { IsWindowEnabled(dialog) }.as_bool() {
            return refused(
                "a message of the dialog is in front of it; answer that first. No file was named",
            );
        }
        match name(dialog, field, path, self.timeout) {
            Ok(true) => Ok(Some(WindowHandle(number(dialog)))),
            Ok(false) => refused(
                "the field of the dialog does not hold the path it was given, so its button was \
                 not pressed",
            ),
            Err(error) => Err(self.io_error(&error, "name the file in the dialog")),
        }
    }
}
