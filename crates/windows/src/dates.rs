//! `set` on a date picker of Windows (`SysDateTimePick32`), as those of
//! Windows Forms are, with a date, a time or both.
//!
//! UI Automation has no way to set one. Windows Forms of .NET Framework
//! offers no value at all, and that of .NET takes a text and does nothing
//! with it. Two ways are left, and each alone falls short:
//!
//! - `DTM_SETSYSTEMTIME` sets the whole of it at once, in no language's
//!   order. But the picker does not tell its app, which goes on with the old
//!   date.
//! - A key tells the app (`DTN_DATETIMECHANGE`). But it changes one part, the
//!   one that was selected last, and which one that is depends on the format,
//!   the language and what was done before. A date typed part by part is
//!   another date in between, and is cut to the days of its month.
//!
//! So the picker is set to what is one step from the date wanted, which its
//! app does not hear, and one press of an arrow makes the step, which it does
//! (`turning`). When the press turned another part than was thought, the app
//! hears of that date too, as while a person types, and the next press is
//! right. Nothing but the picker's own answer says that it has the date.
//!
//! The arrow is sent to the picker and to no window beside it, so no other
//! control takes it, no real key is posted, and nothing takes the focus.
//!
//! Seen on Windows Server 2025, on pickers of .NET Framework 4.8 and of
//! .NET in PowerShell 7 (`tests/own_forms_dates`), and on one of a plain window.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::sleep;
use std::time::Duration;

use windows::Win32::Foundation::{E_ABORT, HWND};
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_CONTROLTYPE_ID, UIA_ComboBoxControlTypeId, UIA_E_ELEMENTNOTENABLED,
    UIA_NativeWindowHandlePropertyId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetClassNameW};
use windows::core::{HRESULT, Result};

use crate::cache;
use crate::mapping::Setting;
use crate::until_modal;

mod moment;
#[cfg(test)]
mod moment_tests;
mod picker;
#[cfg(test)]
mod picker_tests;
mod turning;
#[cfg(test)]
mod turning_tests;

use moment::Wanted;
use picker::Picker;
use turning::Step;

/// What the class of a date picker has in its name. Windows Forms puts
/// more before and after it: "WindowsForms10.SysDateTimePick32.app.0.".
const CLASS: &str = "SysDateTimePick32";

/// How long a picker may take to be done with the last message, once a box of
/// its app has ended the wait for it.
const LEAVES: Duration = Duration::from_millis(100);

const FORMS: &str = "a date picker takes a date as 2027-03-14, a time as 07:30, or both as \
                     2027-03-14T07:30, and nothing was set";

const OPEN: &str = "its calendar is open and takes the keys that would turn it: close it with \
                    `key escape` first; nothing was set";

/// Whether the window that is an element is a date picker. It is asked of
/// Windows and not of the app.
pub(crate) fn is_picker(window: i32) -> bool {
    if window == 0 {
        return false;
    }
    let mut class = [0_u16; 64];
    // SAFETY: the call fills no more than the array it is handed, and
    // answers 0 for a handle that names no window.
    let read = unsafe { GetClassNameW(HWND(window as isize as *mut _), &mut class) } as usize;
    String::from_utf16_lossy(&class[..read]).contains(CLASS)
}

/// The control type of an element that says it is `said`. Windows Forms of
/// .NET calls its date picker a combo box, and that of .NET Framework a pane.
/// It is what `safety` knows as a control that is written in, and what takes
/// typed keys on the agent's own desktop.
pub(crate) fn control_type(said: UIA_CONTROLTYPE_ID, setting: Setting) -> UIA_CONTROLTYPE_ID {
    if setting == Setting::Date {
        UIA_ComboBoxControlTypeId
    } else {
        said
    }
}

/// Fails for a picker that takes no input, itself or as a dialog is in front
/// of its window: a message would change it all the same.
fn enabled(picker: HWND) -> Result<()> {
    // SAFETY: a handle that names no window makes each call return nothing.
    let takes = |window| unsafe { IsWindowEnabled(window) }.as_bool();
    // SAFETY: as above.
    if takes(picker) && takes(unsafe { GetAncestor(picker, GA_ROOT) }) {
        return Ok(());
    }
    Err(HRESULT(UIA_E_ELEMENTNOTENABLED as i32).into())
}

/// Sets the date picker `element` of `window` to the date, the time or both
/// that `text` says. None once it has that, and else why it has not. Each
/// question to its app takes `wait` at most.
pub(crate) fn set(
    element: &IUIAutomationElement,
    window: HWND,
    text: &str,
    wait: Duration,
) -> Result<Option<String>> {
    let Some(wanted) = Wanted::parse(text) else {
        return Ok(Some(FORMS.to_owned()));
    };
    let picker = cache::number(element, UIA_NativeWindowHandlePropertyId)? as isize;
    let of = move || HWND(picker as *mut _);
    enabled(of())?;
    // A box that the app shows on the news of a date ends the wait below.
    let left = Arc::new(AtomicBool::new(false));
    let said = Arc::new(OnceLock::new());
    let (leave, says) = (Arc::clone(&left), Arc::clone(&said));
    until_modal::apart(window, None, move || {
        let picker = Picker::open(of(), wait)?;
        if picker.is_open()? {
            _ = says.set(Some(OPEN.to_owned()));
            return Ok(());
        }
        let kind = picker.kind()?;
        let first = picker.read()?;
        let answer = turning::turn(first, wanted, kind, |step| {
            // Nothing more is turned once nobody waits for it.
            if leave.load(Ordering::Relaxed) && !matches!(step, Step::Hold(_)) {
                return Err(E_ABORT.into());
            }
            picker.take(step)
        })?;
        _ = says.set(answer);
        Ok(())
    })?;
    left.store(true, Ordering::Relaxed);
    if let Some(answer) = said.get() {
        return Ok(answer.clone());
    }
    // The picker is given back what its app knows, if it was between two keys.
    sleep(LEAVES);
    let shows = Picker::open(of(), wait)?.read()?.moment;
    if shows.is_some_and(|shows| wanted.is_in(shows)) {
        return Ok(None);
    }
    Ok(Some(format!(
        "a box of its app came up before the date was whole, and the picker holds {}: answer the \
         box first, then set it again",
        moment::told(shows)
    )))
}
