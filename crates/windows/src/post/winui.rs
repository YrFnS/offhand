//! Text and keys for an element that WinUI 3 draws: its window has one
//! window inside it that takes the keyboard for everything XAML draws there
//! (`SITE`), and a key posted to that one goes to whichever element has the
//! keyboard. So the element is asked to take it, as an element of a page is
//! (`drawn::hold`), and the keys are posted to that window once the element
//! reads as having it, in parts with an ask before each, as for WPF (`wpf`).
//!
//! What ran, on the agent's own desktop (Windows Server 2025, Windows App
//! SDK 2.7.2, `tests/own_winui_lines.rs`):
//!
//! - The window of a WinUI 3 app had three windows inside it, of the
//!   classes `InputNonClientPointerSource`,
//!   `Microsoft.UI.Content.DesktopChildSiteBridge` and `InputSiteWindowClass`.
//!   With none of these checks, a character posted to the top-level window
//!   and to each of the first two changed nothing, and one posted to the
//!   third was in the field that had the keyboard. The nearest window above
//!   a field was that third one.
//! - Asked, a field and a button read as focused, and the app's own
//!   `GotFocus` said the same each time, in ten lines and three asks without
//!   a line. The ask took 12 to 15 ms. UI Automation's `SetFocus` took two
//!   seconds, and the window was no longer the active one after it.
//! - Text for the field that had not the keyboard was in that field and the
//!   other kept what it held. Letters outside ASCII and outside the first
//!   65536 arrived whole. End, Backspace, Tab and Shift+Tab did what they do,
//!   Enter and Space pressed a button that had the keyboard, and Ctrl+A chose
//!   all of a field. A line with one key took 21 to 29 ms, one with three
//!   characters 43 ms.
//! - The person's window in front, their keyboard and their pointer were
//!   the same in 1 799 looks.
//!
//! What gets none:
//!
//! - An element of a window that has not exactly one window of that class
//!   inside it, as with two islands, or has a window for an island of
//!   another class: `unsupported`. The `FrameworkId` is not WinUI 3's alone,
//!   and nothing else was run.
//! - The element that is such a window itself, whose keys would be those of
//!   whichever control has the keyboard: `unsupported`.
//! - An element that another window of the app draws, and one of a window
//!   that another owns or that is never the active one, as a flyout in a
//!   window of its own: `refused`. So is a window that takes no input, as
//!   behind a dialog.
//! - A combo box and its field: `unsupported`, as what a text or a key
//!   chooses there was not run.
//! - Escape for any element, and Enter, which a line break is too, for all
//!   but a button: `refused`, as for WPF, since a dialog gives them to its
//!   default or cancel button unless the element that has the keyboard
//!   takes them, and the line names neither button. A button takes Enter,
//!   and WinUI's own check box does not.
//!
//! After each character of a text the element is read once more. One that
//! no longer has the keyboard gets no more of the text, and the line says
//! how much was posted. A key has no such read, since a key may be there to
//! move the keyboard. Each key asks the element that the last `focus` named
//! again, so two Tab keys after one `focus` go one element on, not two.
//!
//! Not run when this was written: a check box, a list, a field in a dialog
//! or in a flyout, a field that gives the keyboard to another element, a
//! window that is minimized, and what that read costs. The test has them.

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID, UIA_ComboBoxControlTypeId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{IsWindowEnabled, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetClassNameW, GetWindow, GetWindowLongW, WM_CHAR,
    WM_KEYDOWN, WS_EX_NOACTIVATE,
};

use super::{Message, drawn, held, uia, wpf};
use crate::combo_list::below;

/// The `FrameworkId` of the elements XAML draws in a WinUI 3 app.
const XAML: &str = "XAML";

/// The class of the window that takes the keys of what WinUI 3 draws.
pub(crate) const SITE: &str = "InputSiteWindowClass";

/// What the name of a class has when its windows are taken to be ones for
/// the keys of an island, whoever draws it.
const SITES: &str = "InputSite";

fn refused(why: impl Into<String>) -> Error {
    Error::new(ErrorCode::Refused, why)
}

fn unsupported(why: impl Into<String>) -> Error {
    Error::new(ErrorCode::Unsupported, why)
}

/// What is known of an element that XAML draws and that has no window of its
/// own, and of the window its keys are asked for.
pub(crate) struct Drawn {
    /// The control types from the element up.
    pub kinds: Vec<UIA_CONTROLTYPE_ID>,
    /// Whether the window that draws it is that window or inside it.
    pub in_window: bool,
    /// Whether that window has an owner or is never the active one.
    pub popup: bool,
    /// The windows inside that window, each with its class.
    pub inside: Vec<(HWND, String)>,
}

/// Where the keys of an element that WinUI 3 draws go: the window that takes
/// them, and what the element is.
pub(super) type Taken = (HWND, UIA_CONTROLTYPE_ID);

/// Where the keys of `element`, which is no window itself, go when XAML
/// draws it in `window`. None for an element of another framework.
pub(super) fn site(element: &IUIAutomationElement, window: HWND) -> Result<Option<Taken>, Error> {
    taken_by(&drawn::framework(element)?, || {
        let above = drawn::above(element)?;
        // SAFETY: the calls take the handles by value, whatever they name.
        let (root, popup) = unsafe {
            let style = GetWindowLongW(window, GWL_EXSTYLE).cast_unsigned();
            let owned = GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
            let popup = owned || style & WS_EX_NOACTIVATE.0 != 0;
            (GetAncestor(above.host, GA_ROOT), popup)
        };
        let inside = below(window).into_iter();
        Ok(Drawn {
            kinds: above.kinds,
            in_window: held(root, window),
            popup,
            inside: inside.map(|inside| (inside, class(inside))).collect(),
        })
    })
}

/// The name of the class of `window`, empty for a handle that names none.
pub(super) fn class(window: HWND) -> String {
    // No name of a class is longer.
    let mut class = [0_u16; 257];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetClassNameW(window, &mut class) } as usize;
    String::from_utf16_lossy(&class[..length.min(class.len())])
}

/// `unsupported` for an element that is itself a window of the `class` that
/// takes the keys of an island.
pub(crate) fn own_window(class: &str) -> Result<(), Error> {
    if !class.contains(SITES) {
        return Ok(());
    }
    Err(unsupported(
        "this element is the window that takes the keys of everything its app draws in it, \
         and a key posted to it is for whichever control has the keyboard there, which the \
         line does not name. Nothing was posted. `focus #N` on the control that is meant, then \
         the key",
    ))
}

/// Where the keys of an element go that has no window of its own, by the
/// `framework` that draws it: None when that is not XAML, and `drawn` is
/// then not asked for.
pub(crate) fn taken_by(
    framework: &str,
    drawn: impl FnOnce() -> Result<Drawn, Error>,
) -> Result<Option<Taken>, Error> {
    if framework != XAML {
        return Ok(None);
    }
    let drawn = drawn()?;
    let kind = drawn.kinds.first().copied().unwrap_or_default();
    if drawn.kinds.contains(&UIA_ComboBoxControlTypeId) {
        return Err(unsupported(
            "what a text or a key does in a combo box of a WinUI app was not run, so none is \
             posted there. Nothing was posted. `set #N \"text\"` on the combo box writes it",
        ));
    }
    if drawn.popup || !drawn.in_window {
        return Err(refused(
            "a window of its own draws this element, as it draws a flyout or a menu, and keys \
             are posted only for what the app's main window draws. Nothing was posted. `click \
             #N` presses an element that lists `click`, and `set #N \"text\"` fills a field \
             that lists `set`",
        ));
    }
    let mut sites = drawn
        .inside
        .iter()
        .filter(|(_, class)| class.contains(SITES));
    match (sites.next(), sites.next()) {
        (Some((site, class)), None) if class == SITE => Ok(Some((*site, kind))),
        (found, _) => Err(unsupported(format!(
            "XAML draws this element, and its keys are posted only where the session's window \
             has one window inside it that takes them for a WinUI app (`{SITE}`): this one has \
             {}. Nothing was posted. `set #N \"text\"` fills a field that lists `set`",
            match found {
                None => "none",
                Some(_) => "another, or more than one",
            }
        ))),
    }
}

/// `refused` when `messages` for an element of `kind` hold Escape, or Enter
/// for what is no button: Enter presses a button that has the keyboard, so
/// the key is judged by the name of the element the line names.
fn no_button_of_a_dialog(kind: UIA_CONTROLTYPE_ID, messages: &[Message]) -> Result<(), Error> {
    let enter = wpf::has(messages, WM_KEYDOWN, &[VK_RETURN.0]) && kind != UIA_ButtonControlTypeId;
    if !enter && !wpf::has(messages, WM_KEYDOWN, &[VK_ESCAPE.0]) {
        return Ok(());
    }
    Err(refused(
        "in a WinUI app a dialog gives Enter to its default button and Escape to its cancel \
         button, whatever they are called, unless the control that has the keyboard takes the \
         key, and nothing says which it is. So Escape is posted for no control, and Enter, \
         which a line break is too, only for a button, which it presses. Nothing was posted. \
         `click #N` presses the button that is meant, and `set #N \"text\"` writes a text of \
         several lines.",
    ))
}

/// What `each` asks of the app of an element, so that a test can answer
/// for the app.
pub(crate) struct App<'a> {
    /// Whether the element's window takes input now.
    pub enabled: &'a dyn Fn() -> bool,
    /// Has the element take the keyboard: Ok once it reads as having it.
    pub take: &'a dyn Fn() -> Result<(), Error>,
    /// Whether the element reads as the one that has the keyboard.
    pub has: &'a dyn Fn() -> Result<bool, Error>,
}

/// Hands `post` the parts of `messages` for an element of `kind` in turn,
/// each with the ask to make before the part is posted: `refused` for a
/// window that takes no input, as behind a dialog, and else the element is
/// to take the keyboard. After each character the element is read again:
/// `refused` when it no longer has the keyboard, with how many were posted.
/// `refused` before the first for a key a dialog would give to a button of
/// its own.
pub(crate) fn each(
    kind: UIA_CONTROLTYPE_ID,
    messages: &[Message],
    app: &App,
    mut post: impl FnMut(&[Message], &dyn Fn() -> Result<(), Error>) -> Result<(), Error>,
) -> Result<(), Error> {
    no_button_of_a_dialog(kind, messages)?;
    let ask = || match (app.enabled)() {
        true => (app.take)(),
        false => Err(refused(
            "the window takes no input now, as while a dialog of its app is open, and that \
             dialog would take the keys. Nothing was posted. Observe again",
        )),
    };
    let counted = |posted: usize, failed: Error| match posted {
        0 => failed,
        posted => {
            let why = failed.message;
            let told = format!("the first {posted} characters of this part were posted: {why}");
            Error::new(failed.code, told)
        }
    };
    for (sent, part) in wpf::parts(messages).into_iter().enumerate() {
        post(part, &ask).map_err(|failed| counted(sent, failed))?;
        let character = part.first().is_some_and(|one| one.0 == WM_CHAR);
        if character && !(app.has)().map_err(|failed| counted(sent + 1, failed))? {
            return Err(refused(format!(
                "the first {} characters of this part were posted, and the element then no \
                 longer read as the one that has the keyboard: its app gave the keyboard to \
                 another, so no more was posted. Observe again; `set #N \"text\"` fills a field \
                 that lists `set`",
                sent + 1
            )));
        }
    }
    Ok(())
}

/// Whether `window` takes input now.
pub(super) fn enabled(window: HWND) -> bool {
    // SAFETY: the call takes the handle by value, whatever it names.
    unsafe { IsWindowEnabled(window) }.as_bool()
}

/// Whether `element` reads as the one that has the keyboard now.
pub(super) fn has(element: &IUIAutomationElement) -> Result<bool, Error> {
    // SAFETY: `element` is a live COM object, which is all the call needs.
    unsafe { element.CurrentHasKeyboardFocus() }
        .map(|has| has.as_bool())
        .map_err(|failed| uia(failed, "read whether the element has the keyboard"))
}
