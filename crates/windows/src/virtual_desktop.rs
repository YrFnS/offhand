//! Whether a window is on the virtual desktop that the person sees.
//!
//! Windows turns the person's screen to the virtual desktop of a window that
//! is given the front. No list of windows here has one of another virtual
//! desktop, but a session can keep a window that was on this one: the person
//! moves it, or turns to another. So `window front` asks right before it.
//!
//! Windows says it by an object of the shell (`IVirtualDesktopManager`),
//! which answers for a window of any program. Where that has no answer, as
//! while the shell starts again, the compositor's word stands in for it: it
//! hides the windows of every other virtual desktop ("cloaked").
//!
//! Not run: a window on another virtual desktop. Between this look and the
//! front the person can turn to another one still.

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
use windows::core::Result;

use crate::window_list;

/// `refused` when the top-level window `hwnd` is on a virtual desktop that
/// the person does not see. It needs COM on the calling thread, which the
/// platform's has.
pub(crate) fn here(hwnd: HWND) -> std::result::Result<(), Error> {
    seen(on_this_one(hwnd), || window_list::cloaked(hwnd))
}

fn on_this_one(hwnd: HWND) -> Result<bool> {
    // SAFETY: the class id is a valid GUID that outlives the call, and what
    // it makes is a live COM object. The second call takes the handle by
    // value, and fails for one that names no window.
    unsafe {
        let manager: IVirtualDesktopManager =
            CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER)?;
        manager.IsWindowOnCurrentVirtualDesktop(hwnd)
    }
    .map(|on| on.as_bool())
}

/// `here`, by what the shell answers and, where it does not, by whether the
/// compositor has the window `hidden`.
pub(crate) fn seen(
    shell: Result<bool>,
    hidden: impl FnOnce() -> bool,
) -> std::result::Result<(), Error> {
    if shell.unwrap_or_else(|_| !hidden()) {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        "the window is on another virtual desktop than the one the person sees, and bringing it \
         to the front would turn their screen to that one. Windows was not asked. Ask the person \
         to turn to that desktop or to move the window to theirs",
    ))
}
