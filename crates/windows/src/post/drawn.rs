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
//!   menu's items, which another top-level window draws. No document is
//!   above such an item, so it is `unsupported` as the address bar is; an
//!   element of a page that such a window draws is `refused`
//!   (`drawn_there`). Nothing is asked of either.
//! - After a page went to another address, the window of the page
//!   (`Chrome_RenderWidgetHostHWND`) was at times under a window of the
//!   browser that does not show, and stayed there after the ask. The page
//!   took the keys of the browser's window all the same: in 7 posts with
//!   it there, each just after the address bar had the keyboard and text
//!   of its own, the text was in the field asked and the bar held none of
//!   it.
//! - The window of a tab in the background is in that same place, and no
//!   state of either window tells the two apart. The tree does: the
//!   browser's window listed the document of the page it showed in 6 of 6
//!   posts after a page change, 4 of them with that page's window put
//!   away, and did not list the document of a tab in the background. So
//!   the keys of a page whose window is put away are posted only while
//!   the session's window lists that page's document (`Page::listed`, 14
//!   to 30 ms). With the developer tools docked the window lists two
//!   documents, theirs first, so every document it lists is compared.
//! - A field of a tab in the background, named by a `focus` line before a
//!   link opened another tab in front of it, was `refused` without that
//!   check as well: asked, it did not read as focused in 500 ms. One run.
//!
//! Only an element of a page gets its keys this way: a document, or an
//! element with one above it before the window that draws it (`drawn_by`).
//! The address bar took text and Enter in the runs above, which is a way
//! to an address that the gate of `open` never judged, so the controls a
//! browser draws itself stay `unsupported`.
//!
//! A document is not always a web page. The browser's developer tools,
//! docked in its window after F12 and a click on the browser's own "Open
//! DevTools", are a document whose address starts `devtools:`, and text
//! and Enter posted for their console's field ran as script in the page
//! beside them. So core is told the address of an element's page
//! (`Page::address`, the value of its topmost document), and posts keys
//! only for one that `open` would go to unasked.
//!
//! A modifier the browser takes as held is `plain`'s to stop.
//!
//! All of this is for Chromium's elements (`SHOWN`). Of another framework
//! only the text fields of WPF and the elements of WinUI 3 get keys, by the
//! same ask and under rules of their own (`wpf`, `winui`); what else a parent
//! window draws stays `unsupported`.
//! Not run: a frame that another process draws.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{ElementAction, ElementHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomationElement, IUIAutomationLegacyIAccessiblePattern,
    IUIAutomationValuePattern, SELFLAG_TAKEFOCUS, TreeScope_Descendants, UIA_CONTROLTYPE_ID,
    UIA_ControlTypePropertyId, UIA_DocumentControlTypeId, UIA_LegacyIAccessiblePatternId,
    UIA_ValuePatternId,
};
use windows::core::BOOL;

use super::uia;
use crate::tree::TreeReader;

/// The `FrameworkId` of the elements all of the above ran on: Chromium's,
/// which Chrome, Edge and the apps built on it share. A framework is added
/// here by a run, never by a guess.
const SHOWN: [&str; 1] = ["Chrome"];

/// How long an element is given to read as focused after it was asked.
// Fixed: the longest wait in a run was 13 ms, and nothing is typed before the
// element holds the keyboard. A line refused for it can be sent again.
const HOLD_WAIT: Duration = Duration::from_millis(500);

/// Whether a key posted to the window that draws an element of `framework`
/// was shown to reach the element that has the keyboard inside it.
pub(crate) fn shown(framework: &str) -> bool {
    SHOWN.contains(&framework)
}

/// Whether the session's window shows the page of an element whose page's
/// window is the session's or inside it (`in_session`), or is under a
/// top-level window that shows on the desktop or not (`on_desktop`).
/// `listed` says whether the session's window lists the page's document
/// now, and is asked only for a page whose window is put away.
///
/// `refused` for a page that another window on the desktop draws, as a
/// bubble of the same app does: its element would read as focused in its
/// own window while a key posted to the session's went to another. And
/// `refused` for a page whose window is put away and which the session's
/// window does not list, as a tab in the background is: the keys would go
/// to the tab in front. Chromium also puts the window of the page it shows
/// away at times, after the page went to another address; that page is
/// listed, and takes the keys of the browser's window (the module's note).
pub(crate) fn drawn_there(
    in_session: bool,
    on_desktop: bool,
    listed: impl FnOnce() -> Result<bool, Error>,
) -> Result<(), Error> {
    if in_session {
        return Ok(());
    }
    if on_desktop {
        return Err(Error::new(
            ErrorCode::Refused,
            "another window of the app draws this element, as it draws a menu or a bubble, and \
             not the session's window, so a key posted to the session's window would not reach \
             it. Nothing was posted. `click #N` presses an element that lists `click`",
        ));
    }
    if listed()? {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        "this element is of a page that the session's window does not show now, as a tab in \
         the background is, so a key posted to the window would go to the page in front. \
         Nothing was posted. Observe again",
    ))
}

/// One element on the way up from the one a key is for, that one first:
/// its control type, and the window it is when it is one.
pub(crate) type Step = (UIA_CONTROLTYPE_ID, HWND);

/// The window that draws an element, and where on the way up its page is:
/// the window is the nearest element above it which is one, and the page
/// is the topmost document before that window, counted from the element
/// at 0, which may be that document. None for an element of no page: the
/// controls a browser draws itself, its address bar among them, have no
/// document above them, and an address typed there would go round the
/// gate that judges `open`. `stale_ref` when no element above is a window,
/// which is an element that is in no window any more.
pub(crate) fn drawn_by(
    way_up: impl Iterator<Item = Result<Step, Error>>,
) -> Result<(HWND, Option<usize>), Error> {
    let mut page = None;
    for (at, step) in way_up.enumerate() {
        let (kind, window) = step?;
        if !window.is_invalid() {
            return Ok((window, page));
        }
        if kind == UIA_DocumentControlTypeId {
            page = Some(at);
        }
    }
    Err(Error::new(ErrorCode::StaleRef, crate::act::GONE))
}

/// The page of an element that has no window of its own.
pub(crate) struct Page {
    /// The window that draws it: the nearest element above it that is one.
    pub host: HWND,
    /// Its topmost document.
    top: IUIAutomationElement,
    automation: IUIAutomation,
}

/// The page of `element`, which is no window itself, when its keys can be
/// posted through the window that draws it: its framework is one of
/// `SHOWN`, and it is of a page (`drawn_by`). None for any other element.
pub(crate) fn page(element: &IUIAutomationElement) -> Result<Option<Page>, Error> {
    if !shown(&framework(element)?) {
        return Ok(None);
    }
    let above = above(element)?;
    Ok(above.page.map(|top| Page {
        host: above.host,
        top,
        automation: above.automation,
    }))
}

/// What draws `element`, by the name its app gives.
pub(super) fn framework(element: &IUIAutomationElement) -> Result<String, Error> {
    // SAFETY: `element` is a live COM object, which is all the call needs.
    unsafe { element.CurrentFrameworkId() }
        .map(|framework| String::from_utf16_lossy(&framework))
        .map_err(|failed| uia(failed, "say what draws the element"))
}

/// What is above an element up to the window that draws it (`drawn_by`).
pub(super) struct Above {
    pub host: HWND,
    /// Its topmost document.
    page: Option<IUIAutomationElement>,
    /// The control type of the element, and of each above it.
    pub kinds: Vec<UIA_CONTROLTYPE_ID>,
    automation: IUIAutomation,
}

/// What is above `element`, up to the window that draws it.
///
/// Three requests to the element's app for each element on the way up. It
/// walks with a UI Automation client of its own, which costs 0.05 ms to
/// make: the reader's own is the reader's alone.
pub(super) fn above(element: &IUIAutomationElement) -> Result<Above, Error> {
    let walking = "say which window draws the element";
    // SAFETY: the class id is a valid GUID, and COM is initialised on this
    // thread for as long as the platform lives, which holds `element`.
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }
            .map_err(|failed| uia(failed, walking))?;
    // SAFETY: `automation` is a live COM object, which is all the call needs.
    let walker = unsafe { automation.RawViewWalker() }.map_err(|failed| uia(failed, walking))?;
    let (mut next, mut walked, mut kinds) = (Some(element.clone()), Vec::new(), Vec::new());
    let way_up = std::iter::from_fn(|| {
        let at = next.take()?;
        // SAFETY: `at` and `walker` are live COM objects, which is all
        // each of the three calls needs.
        let read = || unsafe {
            let step = (at.CurrentControlType()?, at.CurrentNativeWindowHandle()?);
            Ok((step, crate::cache::found(walker.GetParentElement(&at))?))
        };
        let read: windows::core::Result<_> = read();
        walked.push(at);
        Some(
            read.map_err(|failed| uia(failed, walking))
                .map(|(step, above)| {
                    kinds.push(step.0);
                    next = above;
                    step
                }),
        )
    });
    let (host, page) = drawn_by(way_up)?;
    Ok(Above {
        host,
        page: page.map(|at| walked.swap_remove(at)),
        kinds,
        automation,
    })
}

impl Page {
    /// The page's address: the value of its topmost document, which
    /// Chromium gives as the address shown. Empty for a document that
    /// gives none.
    pub(crate) fn address(&self) -> Result<String, Error> {
        // SAFETY: `top` is a live COM object. The call itself asks the
        // pattern for the interface named and fails when it has none.
        let value: windows::core::Result<IUIAutomationValuePattern> =
            unsafe { self.top.GetCurrentPatternAs(UIA_ValuePatternId) };
        let Ok(value) = value else {
            return Ok(String::new());
        };
        // SAFETY: `value` is a live COM object, which is all the call needs.
        unsafe { value.CurrentValue() }
            .map(|address| String::from_utf16_lossy(&address))
            .map_err(|failed| uia(failed, "read the address of the element's page"))
    }

    /// Whether `window` lists the page's topmost document now: one search
    /// of the window's tree for its documents.
    pub(crate) fn listed(&self, window: HWND) -> Result<bool, Error> {
        let listing = "say which page the window shows";
        let automation = &self.automation;
        // SAFETY: `automation` and what it returns are live COM objects,
        // and the handle and the variant go by value and by reference to
        // a local.
        let documents = || unsafe {
            let window = automation.ElementFromHandle(window)?;
            let kind = VARIANT::from(UIA_DocumentControlTypeId.0);
            let are = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind)?;
            crate::cache::elements(window.FindAll(TreeScope_Descendants, &are))
        };
        let documents = documents().map_err(|failed| uia(failed, listing))?;
        for document in &documents {
            // SAFETY: both are live COM objects, which is all the call needs.
            let same = unsafe { automation.CompareElements(document, &self.top) };
            if same.map_err(|failed| uia(failed, listing))?.as_bool() {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// What `Platform::page` answers: the address of the page of the
/// element `to` of `window`'s latest snapshot, when its keys would go
/// through `window` (`post::field`), and None for any other element.
pub(crate) fn page_of(
    reader: &TreeReader,
    window: HWND,
    to: ElementHandle,
) -> Result<Option<String>, Error> {
    let (element, own) = super::field::named(reader, window, to)?;
    if !own.is_invalid() {
        return Ok(None);
    }
    page(element)?.map(|page| page.address()).transpose()
}

/// Asks `element`, which its parent window draws, to take the keyboard
/// inside that window, and returns once it reads as having it. `refused`
/// when it does not within `HOLD_WAIT`, and `unsupported` where UI
/// Automation would ask for the person's keyboard first
/// (`auto_set_focus_off` is the reader's, see `act::alone`).
pub(crate) fn hold(element: &IUIAutomationElement, auto_set_focus_off: bool) -> Result<(), Error> {
    let asking = "ask the element to take the keyboard of its window";
    match crate::act::alone(&ElementAction::Select, auto_set_focus_off) {
        Ok(()) => {}
        Err(crate::act::Failed::Element(code, why)) => return Err(Error::new(code, why)),
        Err(crate::act::Failed::Os(failed)) => return Err(uia(failed, asking)),
    }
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
                "the element was asked to take the keyboard of its page or window and does not \
                 read as the one that has it, so nothing shows that a key would reach it: the \
                 app may hand the keyboard to another element, or the element takes none as it \
                 is now. \
                 Nothing was posted. Observe again; `set #N \"text\"` fills a field that lists \
                 `set`",
            ));
        }
        sleep(Duration::from_millis(1));
    }
}
