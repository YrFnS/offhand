//! The text an app shows in one element, through its Text pattern: what a
//! document, a log or a long field holds, of which a snapshot prints only
//! the start. And of an element that holds none, what a tooltip of it says.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationTextPattern, UIA_NativeWindowHandlePropertyId,
    UIA_TextPatternId,
};
use windows::core::Result as Read;

use super::WindowsPlatform;
use super::errors::unknown;
use crate::cache;
use crate::classic::Control;

/// The most UTF-16 units of a text that UI Automation gives as the value of
/// a text box it reads through MSAA (Windows 11, a text box and a rich text
/// box of Windows Forms with 176,427). A control that says its value by
/// itself can have more: one of Windows Forms gave 10,008.
const VALUE_UNITS: usize = 4095;

impl WindowsPlatform {
    /// What `Platform::text` does. The text of an element is that of all it
    /// holds, so before it is asked for, one request looks for a field for a
    /// password or for card details there, also for one that no snapshot
    /// lists. That the element is not inside one is known from the snapshot
    /// (`Snapshot::text`).
    pub(super) fn whole_text(
        &self,
        element: ElementHandle,
        most: usize,
    ) -> Result<Option<String>, Error> {
        let Some((window, live)) = self.reader.live(element) else {
            return Err(unknown(element));
        };
        self.admit(window)?;
        let failed = |error| self.read_error(&error);
        let fields = self.reader.fields(window, live).map_err(failed)?;
        if fields.iter().any(RawElement::hides_its_text) {
            return Err(Error::new(
                ErrorCode::Refused,
                "the element is or holds a field for a password or for card details, whose text \
                 is never read; ask for an element beside it",
            ));
        }
        // Both calls count UTF-16 units, and a character is one or two. So a
        // character that this cuts in half comes after the `most` asked for.
        let units = most.saturating_mul(2);
        if let Some(text) = shown(live, units).map_err(failed)? {
            return Ok(Some(text));
        }
        let Some((value, text)) = self.of_window(live, units).map_err(failed)? else {
            return self.reader.explained(live).map_err(failed);
        };
        whole_of(&value, text)
    }

    /// The value of a field that is a window of its own, and the text of
    /// that window: the older text box of Windows Forms has no Text pattern,
    /// nor has a rich text box on offhand's own desktop (`tree::rich_text`),
    /// and its value ends after `VALUE_UNITS`. None for what is no window.
    fn of_window(
        &self,
        element: &IUIAutomationElement,
        units: usize,
    ) -> Read<Option<(String, String)>> {
        let window = cache::number(element, UIA_NativeWindowHandlePropertyId)?;
        if window == 0 {
            return Ok(None);
        }
        let Some(value) = self.reader.value(element)? else {
            return Ok(None);
        };
        let window = Control::new(HWND(window as isize as *mut _), self.timeout);
        Ok(Some((value, window.text(units)?)))
    }
}

/// The `text` of a window whose element has the `value`, when that is the
/// start of it. None when the value is another text, and is whole.
pub(super) fn whole_of(value: &str, text: String) -> Result<Option<String>, Error> {
    // A unit that is half a character ends as a replacement for one, and
    // the value of a rich text box has one of the two that end a line.
    let start = |text: &str| text.replace("\r\n", "\r");
    if start(&text).starts_with(start(value).trim_end_matches('\u{fffd}')) {
        Ok(Some(text))
    } else if value.encode_utf16().count() != VALUE_UNITS {
        Ok(None)
    } else {
        Err(Error::new(
            ErrorCode::Unsupported,
            "the app gives only the start of this text",
        ))
    }
}

/// The first `units` of what `element` shows, where it has so many. None
/// without a Text pattern.
fn shown(element: &IUIAutomationElement, units: usize) -> Read<Option<String>> {
    // SAFETY: `element` is a live COM object. The call itself asks the
    // pattern for the interface and returns nothing when it has none.
    let pattern = cache::found(unsafe { element.GetCurrentPatternAs(UIA_TextPatternId) })?;
    let Some(pattern): Option<IUIAutomationTextPattern> = pattern else {
        return Ok(None);
    };
    let units = i32::try_from(units).unwrap_or(i32::MAX);
    // shortcut: each piece is read from the start of the text again; move
    // the range's start when a document is too long for that.
    // SAFETY: `pattern` and the range it gives are live COM objects, and
    // the count goes by value.
    let text = unsafe { pattern.DocumentRange()?.GetText(units) }?;
    Ok(Some(String::from_utf16_lossy(&text)))
}
