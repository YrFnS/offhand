//! Keys for one part of a web page (`drawn`), behind the checks of every
//! post: for `platform`, which sets a date that way.

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::IUIAutomationElement;
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, IsIconic, IsWindowVisible};

use super::drawn::{drawn_there, hold, page};

/// `refused` while `window`, which shows a page, is minimized. An element of
/// the page can read as having the keyboard then, and Chrome 159 took a text
/// and a key posted for one and gave its page neither, with no error.
pub(super) fn unfolded(window: HWND) -> Result<(), Error> {
    // SAFETY: the call takes the handle by value, whatever it names.
    if !unsafe { IsIconic(window) }.as_bool() {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        "the window is minimized, and a browser gives its page no key then. Nothing was posted. \
         Run `window restore` first. `set #N \"text\"` fills a field that lists `set` as the \
         window is",
    ))
}

/// Posts `messages` for `element` of a page that `window` shows, behind the
/// checks of every post for one (`post::own_window`, `post::guarded`), and
/// with none only asks it to take the keyboard.
pub(crate) fn post_to(
    window: HWND,
    element: &IUIAutomationElement,
    messages: &[super::Message],
    auto_set_focus_off: bool,
) -> Result<(), Error> {
    let Some(page) = page(element)? else {
        return Err(Error::new(ErrorCode::StaleRef, crate::act::GONE));
    };
    // SAFETY: a handle that names no window makes the call return null.
    let root = unsafe { GetAncestor(page.host, GA_ROOT) };
    // SAFETY: the call takes the handle by value, whatever it names.
    let on_desktop = unsafe { IsWindowVisible(root) }.as_bool();
    drawn_there(super::held(root, window), on_desktop, || {
        page.listed(window)
    })?;
    super::guarded(
        || super::plain::plain(window),
        || unfolded(window).and_then(|()| hold(element, auto_set_focus_off)),
        || super::send(messages, |message| super::put(window, window, message)),
    )
}
