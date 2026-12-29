//! How long an app has for one request about all of a window.
//!
//! offhand's own desktop can be hooked, so UI Automation reads the system's
//! controls inside their app, and answers for all of a window at once. A
//! list of 5000 rows took 10 s. Nothing says beforehand how much a window
//! holds, and a request that is given up cannot be made again smaller: the
//! app goes on with it, and answered no other until it was done (Windows 11).
//! So the app has longer for such a request, once it has answered a message
//! in the usual time: one that hangs is told of as soon as before.
//!
//! On the person's desktop it has as long: a table of 500 rows was given up
//! there in the usual time (issue 160).
//!
//! An element out of such a request keeps the longer time for each later
//! call on it, whatever time is set by then. The wait for an action's call
//! ends after the usual time all the same (`until_modal`), and so does the
//! wait for the first request of a read of one such element
//! (`refresh_in_time`). No message goes before that one: Windows fails it
//! at once for a window it calls hung, some 5 s after its app last took a
//! message, as if the usual time had passed. UI Automation answers for such
//! a window at once as well, without its app: a button and a text field then
//! read with no name. What a read asks after its first request has the
//! longer time again, from an app that has just answered.

use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::IUIAutomationElement;
use windows::core::Result;

use super::TreeReader;
use crate::classic::Control;
use crate::until_modal;

/// How many times as long as over any other request: 45 s by default, since
/// an MCP client often gives a call 60 s and would not see offhand's error.
pub(super) const TIMES: u32 = 15;

impl TreeReader {
    /// What `ask` answers, which asks for all of `window` or of a part of it
    /// that can be as long.
    pub(super) fn for_long<T>(&self, window: HWND, ask: impl FnOnce() -> Result<T>) -> Result<T> {
        Control::new(window, self.timeout).answers()?;
        self.wait_most(self.long)?;
        let answer = ask();
        self.wait_most(self.timeout)?;
        answer
    }

    /// `refresh` of an element that may be out of such a request, waited for
    /// no longer than the usual time. The request is a copy: one that is
    /// given up goes on, and holds what it was given.
    pub(crate) fn refresh_in_time(
        &self,
        element: &IUIAutomationElement,
    ) -> Result<IUIAutomationElement> {
        // SAFETY: the request is a live COM object, which is all the call needs.
        let of = (element.clone(), unsafe { self.element_request.Clone() }?);
        until_modal::asked(self.timeout, of, |(element, request)| {
            // SAFETY: both are live COM objects, which is all the call needs.
            unsafe { element.BuildUpdatedCache(request) }
        })
    }

    /// Sets how long the app may take over the requests from here on.
    fn wait_most(&self, time: Duration) -> Result<()> {
        let millis = u32::try_from(time.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        unsafe { self.automation.SetTransactionTimeout(millis) }
    }
}
