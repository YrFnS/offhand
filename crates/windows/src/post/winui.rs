//! Text and keys for an element that WinUI 3 draws: its window has one
//! window inside it that takes the keyboard for everything XAML draws there
//! (`SITE`), and a key posted to that one goes to whichever element has the
//! keyboard. So the element is asked to take it, as an element of a page is
//! (`drawn::hold`), and the keys are posted to that window once the element
//! reads as having it, in parts with an ask before each, as for WPF (`wpf`).
//!
//! What ran, on the agent's own desktop (Windows Server 2025, Windows App
//! SDK 2.7.2, `tests/own_winui_lines.rs`), with none of these checks: the
//! window of a WinUI 3 app had three windows inside it, of the classes
//! `InputNonClientPointerSource`, `Microsoft.UI.Content.DesktopChildSiteBridge`
//! and `InputSiteWindowClass`. A character posted to the top-level window
//! and to each of the first two changed nothing. One posted to the third was
//! in the field that had the keyboard, which read as focused.
//!
//! Only where one window in the session's window is such a one are keys
//! posted. With two, as where a window holds two islands, nothing says
//! which takes the keys of an element: `unsupported`. So is an element
//! where a window is named as one for an island and is of another class:
//! the `FrameworkId` is not WinUI 3's alone, and none but it was run.
//! An element that another window of the app draws, as it draws a flyout, is
//! `refused`, since its keys would go to the session's window. A combo box
//! and its field get none: what a text or a key chooses there was not run.

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_CONTROLTYPE_ID, UIA_ComboBoxControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetClassNameW};

use super::{drawn, held, wpf};
use crate::combo_list::below;

/// The `FrameworkId` of the elements XAML draws in a WinUI 3 app.
const XAML: &str = "XAML";

/// The class of the window that takes the keys of what WinUI 3 draws.
pub(crate) const SITE: &str = "InputSiteWindowClass";

/// What the name of a class has when its windows are taken to be ones for
/// the keys of an island, whoever draws it.
const SITES: &str = "InputSite";

/// The window that takes the keys of `element`, which is no window itself,
/// when XAML draws it in `window`. None for an element of another framework.
pub(super) fn site(element: &IUIAutomationElement, window: HWND) -> Result<Option<HWND>, Error> {
    if drawn::framework(element)? != XAML {
        return Ok(None);
    }
    let above = drawn::above(element)?;
    // SAFETY: a handle that names no window makes the call return null.
    let root = unsafe { GetAncestor(above.host, GA_ROOT) };
    let inside: Vec<(HWND, String)> = below(window)
        .into_iter()
        .map(|inside| (inside, class(inside)))
        .collect();
    taken_by(&above.kinds, held(root, window), &inside).map(Some)
}

/// The name of the class of `window`, empty for a handle that names none.
fn class(window: HWND) -> String {
    let mut class = [0_u16; 64];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetClassNameW(window, &mut class) } as usize;
    String::from_utf16_lossy(&class[..length])
}

/// The window that takes the keys of an element XAML draws: `kinds` are the
/// control types from the element up, `in_session` says whether the window
/// that draws it is the session's or inside it, and `inside` are the windows
/// inside the session's, each with its class.
pub(crate) fn taken_by(
    kinds: &[UIA_CONTROLTYPE_ID],
    in_session: bool,
    inside: &[(HWND, String)],
) -> Result<HWND, Error> {
    if kinds.contains(&UIA_ComboBoxControlTypeId) {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "what a text or a key does in a combo box of a WinUI app was not run, so none is \
             posted there. Nothing was posted. `set #N \"text\"` on the combo box writes it",
        ));
    }
    if !in_session {
        return Err(Error::new(
            ErrorCode::Refused,
            "another window of the app draws this element, as it draws a flyout or a menu, and \
             not the session's window, so a key posted to the session's window would not reach \
             it. Nothing was posted. `click #N` presses an element that lists `click`",
        ));
    }
    let mut sites = inside.iter().filter(|(_, class)| class.contains(SITES));
    match (sites.next(), sites.next()) {
        (Some((site, class)), None) if class == SITE => Ok(*site),
        (found, _) => Err(Error::new(
            ErrorCode::Unsupported,
            format!(
                "XAML draws this element, and its keys are posted only where the session's \
                 window has one window inside it that takes them for a WinUI app \
                 (`{SITE}`): this one has {}. Nothing was posted. `set #N \"text\"` fills a \
                 field that lists `set`",
                match found {
                    None => "none",
                    Some(_) => "another, or more than one",
                }
            ),
        )),
    }
}

/// `drawn::hold` for an element of `window`, and `refused` when the window
/// takes no input, as behind a dialog.
pub(super) fn hold(
    element: &IUIAutomationElement,
    window: HWND,
    auto_set_focus_off: bool,
) -> Result<(), Error> {
    wpf::takes_input(window)?;
    drawn::hold(element, auto_set_focus_off)
}
