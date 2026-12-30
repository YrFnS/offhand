//! Text and keys for a text field that WPF draws in its one window: the
//! field is asked to take the keyboard of that window, as an element of a
//! page is (`drawn`), and the keys are posted to the window.
//!
//! WPF differs from a page in one way that matters. A character that the
//! element with the keyboard does not take is an access key there, with no
//! Alt: it presses the control whose label has that letter underlined. Enter
//! presses the window's default button, and Escape its cancel button, unless
//! the element takes the key. None of the three is what the gate judged. So:
//!
//! - every character and every key has an ask of its own, and the next waits
//!   until the app has taken it (`keys_taken`), since the field's own code
//!   can hand the keyboard on after any of them;
//! - only a text field gets them, and only while it can be written;
//! - Enter, and so a line break in a text, and Escape are `refused`, since
//!   nothing in UI Automation says whether the window has such a button. A line
//!   that names the window itself gets it none of them, and no Space.
//!
//! What ran, on the agent's own desktop (Windows Server 2025, the WPF of the
//! .NET Framework and that of PowerShell 7, `tests/own_wpf_typing.rs`):
//!
//! - 300 asks in turn of three fields with a character after each, 21 runs on
//!   each WPF: all 12 600 characters were in the field asked. The person's
//!   window in front and their keyboard were the same throughout. A character
//!   took 13 to 22 ms. 180 of them, with letters outside ASCII and outside the
//!   first 65536, were whole after 1.9 to 2.6 s.
//! - A field that hands the keyboard on, at once or as the next thing its app
//!   does, and a disabled one never read as having it: `refused`, nothing
//!   typed. A field that moved the keyboard to a button after its second
//!   character was asked again and took the other four. One that could only
//!   be read after its second took no more.
//! - Posted without those checks, `g` for a field that can only be read
//!   pressed the button `_Go`, and Enter and Escape for any field pressed the
//!   default and the cancel button.
//! - With another window of the app in front, or a list or a menu of the
//!   window open, the text was in the field asked and nowhere else. A dialog
//!   took a character posted to the window behind it, so a window that takes
//!   no input is `refused`.
//! - The field of a cell that was being written, and a password field, took
//!   text. Core asks the person about the second.
//! - Escape, posted to the window or to the menu, closed no menu that WPF had
//!   opened for a right click.
//! - A tab in a text was dropped, so it is `refused`; the Tab key is not.
//! - The field of a combo box completed `Pe` to its option `Pears`, a choice
//!   that the gate judges of a `set` line only: `unsupported`.
//!
//! Not allowed: a field in a popup. In one run it took what was posted to the
//! popup and to the window, but no snapshot lists such a popup.

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationValuePattern, UIA_CONTROLTYPE_ID, UIA_ComboBoxControlTypeId,
    UIA_EditControlTypeId, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    IsWindowEnabled, VK_ESCAPE, VK_RETURN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongW, WM_CHAR, WM_KEYDOWN, WM_KEYUP, WS_EX_NOACTIVATE,
};

use super::{Message, drawn, uia};

/// The `FrameworkId` of the elements WPF draws.
const WPF: &str = "WPF";

fn refused(why: impl Into<String>) -> Error {
    Error::new(ErrorCode::Refused, why)
}

/// Whether `element` is a text field that WPF draws in `window` itself.
/// `refused` for one in another window, or in a popup, which is never the
/// active window.
pub(super) fn field(element: &IUIAutomationElement, window: HWND) -> Result<bool, Error> {
    // SAFETY: `element` is a live COM object, which is all the call needs.
    let kind = unsafe { element.CurrentControlType() };
    let kind = kind.map_err(|failed| uia(failed, "say what the element is"))?;
    if kind != UIA_EditControlTypeId || drawn::framework(element)? != WPF {
        return Ok(false);
    }
    let above = drawn::above(element)?;
    no_list(&above.kinds)?;
    // SAFETY: the call takes the handle by value, whatever it names.
    let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) }.cast_unsigned();
    if above.host == window && style & WS_EX_NOACTIVATE.0 == 0 {
        return Ok(true);
    }
    Err(refused(
        "a popup or another window of the app draws this field, and nothing shows that a key \
         posted to the session's window reaches it. Nothing was posted. `set #N \"text\"` \
         fills a field that lists `set`",
    ))
}

/// `unsupported` for a field with a combo box above it, where `kinds` are the
/// control types from the field up.
pub(crate) fn no_list(kinds: &[UIA_CONTROLTYPE_ID]) -> Result<(), Error> {
    if !kinds.contains(&UIA_ComboBoxControlTypeId) {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Unsupported,
        "text typed into the field of a combo box of a WPF app chooses the first option that \
         starts with it, so no key is posted there. Nothing was posted. `set #N \"text\"` on the \
         combo box writes it",
    ))
}

/// Whether one of `messages` is a message `of` one of `keys`.
fn has(messages: &[Message], of: u32, keys: &[u16]) -> bool {
    let is = |one: &Message| one.0 == of && keys.iter().any(|key| usize::from(*key) == one.1);
    messages.iter().any(is)
}

/// `refused` when a key for a WPF window itself is one that presses a control
/// or a button of it: it goes to whichever control has the keyboard there.
pub(crate) fn window(messages: &[Message]) -> Result<(), Error> {
    if !has(
        messages,
        WM_KEYDOWN,
        &[VK_RETURN.0, VK_SPACE.0, VK_ESCAPE.0],
    ) {
        return Ok(());
    }
    Err(refused(
        "in a WPF app Enter, Space and Escape for the window itself press whichever control has \
         its keyboard, or its default or cancel button, and nothing says which that is. Nothing \
         was posted. `click #N` presses the one that is meant",
    ))
}

/// Hands `post` the `parts` of `messages` in turn. `refused` before the first
/// when one of them presses a button of the window, or is a tab in a text.
pub(crate) fn each(
    messages: &[Message],
    post: impl FnMut(&[Message]) -> Result<(), Error>,
) -> Result<(), Error> {
    if has(messages, WM_KEYDOWN, &[VK_RETURN.0, VK_ESCAPE.0]) {
        return Err(refused(
            "in a WPF app Enter presses the default button of the window and Escape its cancel \
             button, whatever they are called, unless the field takes the key, and nothing says \
             which it is. So neither is posted there, and a line break is Enter. Nothing was \
             posted. `click #N` presses the button that is meant, and `set #N \"text\"` writes a \
             text of several lines.",
        ));
    }
    if has(messages, WM_CHAR, &[u16::from(b'\t')]) {
        return Err(refused(
            "a WPF app drops a tab in typed text. Nothing was posted. `key tab` presses the key, \
             and `set #N \"text\"` writes a text with a tab in it",
        ));
    }
    in_turn(messages, post)
}

/// Hands `post` the `parts` of `messages` in turn. One that fails after the
/// first says how many were posted.
pub(crate) fn in_turn(
    messages: &[Message],
    mut post: impl FnMut(&[Message]) -> Result<(), Error>,
) -> Result<(), Error> {
    for (sent, part) in parts(messages).into_iter().enumerate() {
        post(part).map_err(|failed| match sent {
            0 => failed,
            sent => {
                let why = failed.message;
                let told = format!("the first {sent} characters of this part were posted: {why}");
                Error::new(failed.code, told)
            }
        })?;
    }
    Ok(())
}

/// `messages` as they are posted: a character of a text is a part, and so
/// are the two halves of one outside the first 65536, and the press and the
/// release of a key.
pub(crate) fn parts(messages: &[Message]) -> Vec<&[Message]> {
    let whole = |one: &Message, next: &Message| {
        let half = next.0 == WM_CHAR && (0xDC00..0xE000).contains(&next.1);
        half || (one.0 == WM_KEYDOWN && next.0 == WM_KEYUP)
    };
    messages.chunk_by(whole).collect()
}

/// `refused` when `window` takes no input, as behind a dialog.
pub(super) fn takes_input(window: HWND) -> Result<(), Error> {
    // SAFETY: the call takes the handle by value, whatever it names.
    if unsafe { IsWindowEnabled(window) }.as_bool() {
        return Ok(());
    }
    Err(refused(
        "the window takes no input now, as while a dialog of its app is open, and that dialog \
         would take the keys. Nothing was posted. Observe again",
    ))
}

/// `drawn::hold` for a field of `window`, and `refused` when the window takes
/// no input, as behind a dialog, or the field can only be read.
pub(super) fn hold(
    element: &IUIAutomationElement,
    window: HWND,
    auto_set_focus_off: bool,
) -> Result<(), Error> {
    takes_input(window)?;
    drawn::hold(element, auto_set_focus_off)?;
    // SAFETY: `element` is a live COM object. The call itself asks the
    // pattern for the interface named and fails when it has none.
    let only_read = unsafe {
        let value = element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId);
        value.and_then(|value| value.CurrentIsReadOnly())
    };
    let only_read = only_read.map_err(|failed| uia(failed, "say whether the field is written"))?;
    if only_read.as_bool() {
        return Err(refused(
            "the field can only be read now, and in a WPF app a character that a field does not \
             take presses the control that has it as its access key. Nothing was posted",
        ));
    }
    Ok(())
}
