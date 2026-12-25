//! A control that holds a number between two others (the RangeValue
//! pattern) and offers its app no other way to set it, as a slider of WPF
//! does. Its app is told of the number as of one a person chose.
//!
//! The controls of the system and of Windows Forms are left out: their app
//! was not seen to hear of a number that UI Automation sets, and a control
//! that shows another number than its app has is worse than none.

use std::result;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationRangeValuePattern, UIA_CONTROLTYPE_ID,
    UIA_RangeValuePatternId, UIA_SliderControlTypeId, UIA_SpinnerControlTypeId,
};
use windows::core::Result;

use crate::act::{Failed, unsupported};
use crate::mapping::{CHROMIUM, SYSTEM_CONTROLS};
use crate::until_modal;

pub(crate) const NO_NUMBER: &str = "a slider takes a number and nothing else";

/// A slider or a number box, and no progress or scroll bar.
pub(crate) const ROLES: [UIA_CONTROLTYPE_ID; 2] =
    [UIA_SliderControlTypeId, UIA_SpinnerControlTypeId];

/// Whether an element with the pattern is one to set a number in. A
/// browser's sliders have the Value pattern too, by which they are read and set.
pub(crate) fn is_one(control_type: UIA_CONTROLTYPE_ID, framework: &str) -> bool {
    ROLES.contains(&control_type) && ![SYSTEM_CONTROLS, "WinForm", CHROMIUM].contains(&framework)
}

/// The number `text` says, None for what is none.
pub(crate) fn number(text: &str) -> Option<f64> {
    text.trim().parse().ok().filter(|n: &f64| n.is_finite())
}

/// Why a control that takes the numbers from `least` to `most`, and is
/// `fixed` or not, does not take `text`; None when it does. An app may answer
/// a number outside with an error or by the nearest that it has, so it is
/// not asked.
pub(crate) fn refusal(text: &str, (least, most): (f64, f64), fixed: bool) -> Option<String> {
    let Some(wanted) = number(text) else {
        return Some(NO_NUMBER.to_owned());
    };
    if fixed {
        Some("its number can only be read".to_owned())
    } else if (least..=most).contains(&wanted) {
        None
    } else {
        Some(format!(
            "{wanted} is outside what this takes, which is {least} to {most}; nothing was set"
        ))
    }
}

fn pattern(element: &IUIAutomationElement) -> Result<IUIAutomationRangeValuePattern> {
    // SAFETY: `element` is a live COM object. The call itself asks the
    // pattern for the interface and fails when it has none.
    unsafe { element.GetCurrentPatternAs(UIA_RangeValuePatternId) }
}

/// `refusal` for `element` as it is right now.
pub(crate) fn refuses(element: &IUIAutomationElement, text: &str) -> Result<Option<String>> {
    let range = pattern(element)?;
    // SAFETY: `range` is a live COM object, which is all the calls need.
    let (least, most, fixed) = unsafe {
        (
            range.CurrentMinimum()?,
            range.CurrentMaximum()?,
            range.CurrentIsReadOnly()?,
        )
    };
    Ok(refusal(text, (least, most), fixed.as_bool()))
}

/// Sets `element` of `window` to the number `text` says.
pub(crate) fn set(
    element: &IUIAutomationElement,
    window: HWND,
    text: &str,
) -> result::Result<(), Failed> {
    let to = number(text).ok_or(unsupported(NO_NUMBER))?;
    let done = until_modal::run(window, pattern(element)?, move |range| {
        // SAFETY: `range` is a live COM object, which is all the call needs.
        unsafe { range.SetValue(to) }
    });
    Ok(done?)
}
