//! How long an app on offhand's own desktop has for one request about all of
//! a window.
//!
//! That desktop can be hooked, so UI Automation reads the system's controls
//! inside their app, and answers for all of a window at once. A list of
//! 5000 rows took 10 s. Nothing says beforehand how much a window holds,
//! and a request that is given up cannot be made again smaller: the app
//! goes on with it, and answered no other until it was done (Windows 11).
//! So the app has longer for such a request, once it has answered a message
//! in the usual time: one that hangs is told of as soon as before.
//!
//! On the person's desktop the usual time holds: there the app is theirs,
//! and does nothing else while it answers.

use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::core::Result;

use super::TreeReader;
use crate::classic::Control;

/// How many times as long as over any other request: 45 s by default, since
/// an MCP client often gives a call 60 s and would not see offhand's error.
const TIMES: u32 = 15;

impl TreeReader {
    /// Gives the apps `TIMES` as long for what `for_long` asks.
    pub(crate) const fn read_for_long(&mut self) {
        self.long = self.timeout.saturating_mul(TIMES);
    }

    /// What `ask` answers, which asks for all of `window` or of a part of it
    /// that can be as long.
    pub(super) fn for_long<T>(&self, window: HWND, ask: impl FnOnce() -> Result<T>) -> Result<T> {
        if self.long == self.timeout {
            return ask();
        }
        Control::new(window, self.timeout).answers()?;
        self.wait_most(self.long)?;
        let answer = ask();
        self.wait_most(self.timeout)?;
        answer
    }

    /// Sets how long the app may take over the requests from here on.
    fn wait_most(&self, time: Duration) -> Result<()> {
        let millis = u32::try_from(time.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        unsafe { self.automation.SetTransactionTimeout(millis) }
    }
}
