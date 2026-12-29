//! The window a handle names, and whether it is still the one that was
//! listed under it (see `WindowsPlatform`).

use std::ffi::c_void;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{CaptureTarget, Captured, WindowHandle};
use windows::Win32::Foundation::HWND;

use super::WindowsPlatform;
use crate::listed::{Seen, Verdict};
use crate::window_list;

impl WindowsPlatform {
    /// What `Platform::capture` answers.
    pub(super) fn pictured_now(&self, target: CaptureTarget) -> Result<Captured, Error> {
        match target {
            // offhand's own window is refused here too, like every read.
            CaptureTarget::Window(window) => {
                self.admit(hwnd(window))?;
                // Its app takes part in the drawing, and is not waited for.
                let awake = crate::tree::hung::all_awake(hwnd(window));
                awake.map_err(|hung| self.io_error(&hung, "draw the window"))?;
                crate::capture::window(hwnd(window), self.timeout)
            }
            CaptureTarget::Display(number) => match &self.own {
                Some(_) => Err(crate::own_desktop::no_display()),
                None => crate::capture::display(number),
            },
        }
    }

    /// Fails unless `window` is still the window that was listed under
    /// its handle, and is not offhand's own. One opening of the window's
    /// process answers both.
    ///
    /// offhand's own window, in this process or another, is refused: the
    /// only one offhand makes is the question to the person at the machine,
    /// and a caller that could read it or act on it could answer it.
    pub(super) fn listed_still(&self, window: HWND) -> Result<(), Error> {
        let maker = window_list::maker(window);
        if maker.ours() || window_list::asks(window) {
            return Err(Error::new(
                ErrorCode::Refused,
                "the window is offhand's own, and offhand neither reads its own windows nor acts \
                 on them",
            ));
        }
        let handle = number(window);
        match self.listed.judge(handle, maker.seen()) {
            Verdict::Same => Ok(()),
            Verdict::Gone => Err(Error::new(
                ErrorCode::StaleRef,
                format!("no window has the handle {handle}; list the windows again"),
            )),
            Verdict::Unknown => Err(Error::new(
                ErrorCode::Io,
                format!(
                    "Windows will not say which process made the window {handle}, so nothing \
                     shows that it is still the window that was listed"
                ),
            )),
        }
    }
}

pub(super) fn hwnd(window: WindowHandle) -> HWND {
    HWND(window.0 as usize as *mut c_void)
}

#[cfg(test)]
impl WindowsPlatform {
    /// What Windows does when it gives the handle of a closed window to a
    /// new one, which no test can make it do: from here on the window that
    /// has `window`'s number was made by another process than the one
    /// remembered, a later one with the same id.
    pub(crate) fn hand_to_another(&mut self, window: WindowHandle) {
        let Seen::Owned(mut owner) = now(window.0) else {
            panic!("the window is there, and Windows says who made it");
        };
        owner.started -= 1;
        self.listed.relist([(window.0, owner)], now);
    }
}

/// The number a window handle is given out as.
pub(super) fn number(window: HWND) -> u64 {
    window.0 as usize as u64
}

/// What Windows says right now of the window with the handle `handle`.
pub(super) fn now(handle: u64) -> Seen {
    window_list::maker(hwnd(WindowHandle(handle))).seen()
}
