//! What is above an element, for `behind`: whether it is in a drop-down
//! list, and whether its control answers UI Automation itself. It is asked
//! for one press only, that of an element of a pair of
//! `behind::PRESSED_BEHIND` in a window that is not in front.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_ComboBoxControlTypeId, UIA_ControlTypePropertyId,
    UiaHasServerSideProvider,
};
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor};
use windows::core::Result;

use super::TreeReader;
use crate::behind::Above;
use crate::platform::owned;
use crate::{cache, until_modal};

/// `Above` by what was read of an element: the control type of what a walk
/// up to the nearest combo box gave, which is nothing, or the desktop, with
/// none above; the top-level window that holds the nearest window above it
/// and the window acted on; the owner of that one, or a null handle; and
/// whether the nearest window answers UI Automation itself.
pub(super) fn told(
    walked_to: Option<i32>,
    (top, window): (HWND, HWND),
    owner: HWND,
    own_provider: bool,
) -> Above {
    Above {
        combo_box: walked_to == Some(UIA_ComboBoxControlTypeId.0),
        in_window: top == window,
        owned: !owner.is_invalid(),
        own_provider,
    }
}

impl TreeReader {
    /// What is above `element`, which was read in the window `window`. It
    /// costs two requests, which UI Automation ends after the time it gives
    /// the element (`until_modal`), and a question to the nearest window
    /// above it, which has the reader's timeout. Whether `window` has an
    /// owner is asked of Windows and not of its app. None where that cannot
    /// be told: a request or the question failed or was not answered in
    /// time, or no window was found above the element.
    pub(crate) fn above(&self, element: &IUIAutomationElement, window: HWND) -> Option<Above> {
        let read = || -> Result<Option<Above>> {
            let (kind, combo_box) = (UIA_ControlTypePropertyId, UIA_ComboBoxControlTypeId.0);
            // SAFETY: `automation` is a live COM object and the variant outlives the call.
            let is_one =
                unsafe { (self.automation).CreatePropertyCondition(kind, &combo_box.into()) }?;
            // SAFETY: both are live COM objects, which is all the call needs.
            let walker = unsafe { self.automation.CreateTreeWalker(&is_one) }?;
            let place = self.place_request()?;
            // SAFETY: all three are live COM objects, which is all the call needs.
            let nearest = unsafe { walker.GetParentElementBuildCache(element, &place) };
            let walked_to = match cache::found(nearest)? {
                Some(nearest) => Some(cache::number(&nearest, kind)?),
                None => None,
            };
            let Some((_, inside)) = self.window_above(element)? else {
                return Ok(None);
            };
            // SAFETY: the call takes the handle by value, whatever it names.
            let top = unsafe { GetAncestor(inside, GA_ROOT) };
            // It waits for the window's thread (`classic`), so it has the
            // usual time. No answer by then is not known, and not a no.
            // SAFETY: the call takes the handle by value, whatever it names.
            let ask = |inside: &HWND| Ok(unsafe { UiaHasServerSideProvider(*inside) }.as_bool());
            let own_provider = until_modal::asked(self.timeout, inside, ask)?;
            let owner = owned::above(window);
            Ok(Some(told(walked_to, (top, window), owner, own_provider)))
        };
        read().ok().flatten()
    }
}
