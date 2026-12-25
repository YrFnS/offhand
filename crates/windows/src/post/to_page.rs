//! Keys for one part of a web page (`drawn`), behind the checks of every
//! post: for `platform`, which sets a date that way.

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::IUIAutomationElement;
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, IsWindowVisible};

use super::drawn::{drawn_there, hold, page};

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
        || hold(element, auto_set_focus_off),
        || super::send(messages, |message| super::put(window, window, message)),
    )
}
