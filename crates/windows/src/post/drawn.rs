//! Keys for an element that its parent window draws: it has no window of
//! its own, and a key posted to the window that draws it goes to whichever
//! element has the keyboard inside that window. So the element is asked to
//! take that keyboard, and nothing is posted until it reads as having it.
//!
//! The ask is the accessibility action that gives an element the focus
//! (`IAccessible::accSelect` with `SELFLAG_TAKEFOCUS`, reached through UI
//! Automation's LegacyIAccessible pattern), and the read is the element's
//! own `HasKeyboardFocus`. Both go to the element's app and to nothing
//! else. UI Automation's `SetFocus` is not used: on the agent's own
//! desktop it returns after two seconds, as `act::alone` says.
//!
//! What ran, on Edge 159 on the agent's own desktop, with a page from a
//! file that notes every key it is given:
//!
//! - Before any ask, a character posted to the browser's window or to the
//!   window of its page reached no field.
//! - After the ask, the element read as focused 1 to 13 ms later, and
//!   characters and keys posted to the browser's window reached it: a text
//!   field, a multi-line one (Enter made a line), a button and a link
//!   (Enter pressed each), and a field of a frame inside the page. A
//!   password field read as focused too; what it then held was not read.
//! - The read alone shows nothing. With the keyboard in the browser's
//!   address bar, the field of the page that had it before still read as
//!   focused, and a character posted then went to the address bar. Asked
//!   again, that field took the next character. So every post has its own
//!   ask before it.
//! - 300 asks in turn of the address bar and two fields of the page, with
//!   one character posted after each, three runs: each of the 900
//!   characters was in the element asked, and none anywhere else.
//! - A field whose page hands the keyboard on when the field gets it, and
//!   a disabled one, never read as focused: `refused`, nothing posted.
//! - A text posted in parts with an ask before each was read back in
//!   order, with letters outside ASCII and outside the first 65536.
//! - The person's window in front and the window with their keyboard, read
//!   every 5 ms, were the same throughout those three runs.
//! - With the browser's own menu open, the browser's window listed the
//!   menu's items, which another top-level window draws: a key for one of
//!   them was `refused` (`drawn_there`), and nothing was asked of it.
//! - After a page went to another address, the window of the page
//!   (`Chrome_RenderWidgetHostHWND`) was at times under a window of the
//!   browser that does not show, and stayed there after the ask. The page
//!   took the keys of the browser's window all the same: in 7 posts with
//!   it there, each just after the address bar had the keyboard and text
//!   of its own, the text was in the field asked and the bar held none of
//!   it.
//!
//! Only an element of a page gets its keys this way: a document, or an
//! element with one above it before the window that draws it (`drawn_by`).
//! The address bar took text and Enter in the runs above, which is a way
//! to an address that the gate of `open` never judged, so the controls a
//! browser draws itself stay `unsupported`.
//!
//! A modifier the browser takes as held is `plain`'s to stop.
//!
//! Not run: any framework but Chromium's, so another one's elements stay
//! `unsupported` (`SHOWN`); a frame that another process draws.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::ElementAction;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomationElement, IUIAutomationLegacyIAccessiblePattern,
    SELFLAG_TAKEFOCUS, UIA_CONTROLTYPE_ID, UIA_DocumentControlTypeId,
    UIA_LegacyIAccessiblePatternId,
};
use windows::core::BOOL;

use super::uia;

/// The `FrameworkId` of the elements all of the above ran on: Chromium's,
/// which Chrome, Edge and the apps built on it share. A framework is added
/// here by a run, never by a guess.
const SHOWN: [&str; 1] = ["Chrome"];

/// How long an element is given to read as focused after it was asked.
// shortcut: a constant, since the longest wait in a run was 13 ms; make it
// a setting when a page is met that answers slower than this allows.
const HOLD_WAIT: Duration = Duration::from_millis(500);

/// Whether a key posted to the window that draws an element of `framework`
/// was shown to reach the element that has the keyboard inside it.
pub(crate) fn shown(framework: &str) -> bool {
    SHOWN.contains(&framework)
}

/// `refused` when a window that is neither the session's nor inside it
/// (`in_session`) draws the element and shows on the desktop
/// (`on_desktop`): a menu or a bubble of the same app, whose elements the
/// session's window lists all the same. Such an element would read as
/// focused in its own window while a key posted to the session's went to
/// another element.
///
/// A window that does not show draws nothing. Chromium at times moves the
/// window of a page under one after the page went to another address, and
/// the page still takes the keys of the browser's window: see the module's
/// note.
pub(crate) fn drawn_there(in_session: bool, on_desktop: bool) -> Result<(), Error> {
    if in_session || !on_desktop {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        "another window of the app draws this element, as it draws a menu or a bubble, and not \
         the session's window, so a key posted to the session's window would not reach it. \
         Nothing was posted. `click #N` presses an element that lists `click`",
    ))
}

/// One element on the way up from the one a key is for, that one first:
/// its control type, and the window it is when it is one.
pub(crate) type Step = (UIA_CONTROLTYPE_ID, HWND);

/// The window that draws an element, and whether the element is of a page:
/// the window is the nearest element above it which is one, and a page's
/// element is a document or has one above it before that window. The
/// controls a browser draws itself, its address bar among them, have none,
/// and an address typed there would go round the gate that judges `open`.
/// `stale_ref` when no element above is a window, which is an element that
/// is in no window any more.
pub(crate) fn drawn_by(
    way_up: impl Iterator<Item = Result<Step, Error>>,
) -> Result<(HWND, bool), Error> {
    let mut in_page = false;
    for step in way_up {
        let (kind, window) = step?;
        if !window.is_invalid() {
            return Ok((window, in_page));
        }
        in_page |= kind == UIA_DocumentControlTypeId;
    }
    Err(Error::new(ErrorCode::StaleRef, crate::act::GONE))
}

/// `drawn_by` for `element`, which is no window itself.
///
/// Two requests to the element's app for each element on the way up. It
/// walks with a UI Automation client of its own, which costs 0.05 ms to
/// make: the reader's own is the reader's alone.
pub(crate) fn host(element: &IUIAutomationElement) -> Result<(HWND, bool), Error> {
    let walking = "say which window draws the element";
    // SAFETY: the class id is a valid GUID, and COM is initialised on this
    // thread for as long as the platform lives, which holds `element`.
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }
            .map_err(|failed| uia(failed, walking))?;
    // SAFETY: `automation` is a live COM object, which is all the call needs.
    let walker = unsafe { automation.RawViewWalker() }.map_err(|failed| uia(failed, walking))?;
    let mut next = Some(element.clone());
    drawn_by(std::iter::from_fn(|| {
        let at = next.take()?;
        // SAFETY: `at` and `walker` are live COM objects, which is all
        // each of the three calls needs.
        let read = || unsafe {
            let step = (at.CurrentControlType()?, at.CurrentNativeWindowHandle()?);
            Ok((step, crate::cache::found(walker.GetParentElement(&at))?))
        };
        let read: windows::core::Result<_> = read();
        Some(
            read.map_err(|failed| uia(failed, walking))
                .map(|(step, above)| {
                    next = above;
                    step
                }),
        )
    }))
}

/// Asks `element`, which its parent window draws, to take the keyboard
/// inside that window, and returns once it reads as having it. `refused`
/// when it does not within `HOLD_WAIT`, and `unsupported` where UI
/// Automation would ask for the person's keyboard first
/// (`auto_set_focus_off` is the reader's, see `act::alone`).
pub(crate) fn hold(element: &IUIAutomationElement, auto_set_focus_off: bool) -> Result<(), Error> {
    if let Err(crate::act::Failed::Element(code, why)) =
        crate::act::alone(&ElementAction::Select, auto_set_focus_off)
    {
        return Err(Error::new(code, why));
    }
    let asking = "ask the element to take the keyboard of its window";
    // SAFETY: `element` is a live COM object. The call itself asks the
    // pattern for the interface named and fails when it has none.
    let legacy: IUIAutomationLegacyIAccessiblePattern =
        unsafe { element.GetCurrentPatternAs(UIA_LegacyIAccessiblePatternId) }
            .map_err(|failed| uia(failed, asking))?;
    // SAFETY: `legacy` is a live COM object, and the flag goes by value.
    unsafe { legacy.Select(SELFLAG_TAKEFOCUS as i32) }.map_err(|failed| uia(failed, asking))?;
    let reads = || {
        // SAFETY: `element` is a live COM object, which is all the call needs.
        let focused = unsafe { element.CurrentHasKeyboardFocus() };
        focused
            .map(BOOL::as_bool)
            .map_err(|failed| uia(failed, "read whether the element has the keyboard"))
    };
    waited(reads, HOLD_WAIT)
}

/// Ok once `reads` says that the element has the keyboard of its window,
/// asked again every millisecond for `wait` at most and at least once.
/// `refused` when it never does; a read that fails ends the wait.
pub(crate) fn waited(
    mut reads: impl FnMut() -> Result<bool, Error>,
    wait: Duration,
) -> Result<(), Error> {
    let started = Instant::now();
    loop {
        if reads()? {
            return Ok(());
        }
        if started.elapsed() >= wait {
            return Err(Error::new(
                ErrorCode::Refused,
                "the element was asked to take the keyboard of its page and does not read as \
                 the one that has it, so nothing shows that a key would reach it: the page may \
                 hand the keyboard to another element, or the element takes none as it is now. \
                 Nothing was posted. Observe again; `set #N \"text\"` fills a field that lists \
                 `set`",
            ));
        }
        sleep(Duration::from_millis(1));
    }
}
