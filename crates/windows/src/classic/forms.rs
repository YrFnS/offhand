//! A press in a Windows Forms app, by the messages of a click.
//!
//! Windows Forms runs what its app does on a click inside UI Automation's
//! Invoke, Toggle or Select. One that opens a dialog so keeps that call
//! until the dialog is closed, and until then the app answers no program
//! that asks through UI Automation: offhand saw the dialog come up and could
//! neither read nor answer it. While a message is out the app does answer.
//!
//! - A button, a check box or a radio button is a window of its own, and
//!   `BM_CLICK` presses it: learn.microsoft.com, "BM_CLICK message".
//! - An item of a menu, a menu bar, a toolbar or a status bar, and a button
//!   in a table, is drawn by the window it is in, which hears the mouse
//!   there. UI Automation has the item of an open menu below the item that
//!   opened it, in the window of the bar, so the window is told by where the
//!   item is.
//!
//! Both are sent with a callback. A posted message can be overtaken by the
//! next question to the app, and to one sent with a time limit a dialog that
//! needs another process, as one that saves a file does, cannot open
//! (`RPC_E_CANTCALLOUT_ININPUTSYNCCALL`).
//!
//! What a click could press by mistake is left to Invoke: an item whose
//! middle is in two windows, or below a header or a scroll bar of its table.
//!
//! Seen on Windows 11 on windows of .NET 11 and of .NET Framework, with its
//! accessibility of version 4.8 and with the older one, which does not say
//! that a cell of a table is a button: that one is still pressed through
//! Invoke (`tests/own_modal_forms`).

use std::cell::Cell;
use std::iter::once;
use std::result;
use std::time::{Duration, Instant};

use offhand_core::actions::Button;
use offhand_core::platform::ElementAction;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WIN32_ERROR, WPARAM};
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId,
    UIA_DataGridControlTypeId, UIA_E_ELEMENTNOTENABLED, UIA_E_TIMEOUT, UIA_MenuBarControlTypeId,
    UIA_MenuControlTypeId, UIA_NativeWindowHandlePropertyId, UIA_StatusBarControlTypeId,
    UIA_TableControlTypeId, UIA_ToolBarControlTypeId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, CWP_SKIPINVISIBLE, ChildWindowFromPointEx, GA_ROOT, GetAncestor, GetClassNameW, MSG,
    MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, SendMessageCallbackW,
    WM_MOUSEMOVE,
};
use windows::core::{HRESULT, Result};

use super::control::unsent;
use crate::act::{self, Failed};
use crate::cache;
use crate::mapping;
use crate::post::{Message, clicked, place_in};
use crate::tree::{self, TreeReader};
use crate::until_modal;

/// How the class of every window of Windows Forms begins, and that of one
/// that is a button, a check box or a radio button. .NET 11 writes the same
/// ones in other letters: "WindowsForms10.Button.".
const FORMS: &str = "WindowsForms10.";
pub(crate) const BUTTON: &str = "WindowsForms10.BUTTON.";

thread_local! {
    /// How many messages of this thread's click the app has yet to answer.
    static LEFT: Cell<usize> = const { Cell::new(0) };
}

/// The messages that press one element, and how long the app may take.
#[derive(Debug, Clone)]
pub(crate) struct Click {
    // A number, since a handle may not go to another thread.
    to: isize,
    messages: Vec<Message>,
    wait: Duration,
}

/// Whether `class` begins `with` this, in any case.
pub(crate) fn begins(class: &str, with: &str) -> bool {
    (class.get(..with.len())).is_some_and(|start| start.eq_ignore_ascii_case(with))
}

fn class(window: HWND) -> String {
    let mut class = [0_u16; 64];
    // SAFETY: the call fills no more than the array it is handed, and
    // answers 0 for a handle that names no window.
    let read = unsafe { GetClassNameW(window, &mut class) } as usize;
    String::from_utf16_lossy(&class[..read])
}

/// Whether a click presses an element with the control type `role` that what
/// has the control type `above` draws: any item of a menu or a bar, and of a
/// table the buttons alone. A click on another cell is no press of it.
pub(crate) fn clicks(role: UIA_CONTROLTYPE_ID, above: UIA_CONTROLTYPE_ID) -> bool {
    let bars = [
        UIA_MenuControlTypeId,
        UIA_MenuBarControlTypeId,
        UIA_ToolBarControlTypeId,
        UIA_StatusBarControlTypeId,
    ];
    bars.contains(&above) || (tables(above) && role == UIA_ButtonControlTypeId)
}

fn tables(role: UIA_CONTROLTYPE_ID) -> bool {
    [UIA_TableControlTypeId, UIA_DataGridControlTypeId].contains(&role)
}

/// Whether no control inside `window`, such as a scroll bar, is at the place
/// `at` of it, as `place_in` gave it.
fn bare((window, at): (HWND, isize)) -> bool {
    let point = POINT {
        x: i32::from(at as i16),
        y: i32::from((at >> 16) as i16),
    };
    // SAFETY: the call takes the point by value, and returns null for a
    // handle that names no window.
    let innermost = unsafe { ChildWindowFromPointEx(window, point, CWP_SKIPINVISIBLE) };
    innermost == window
}

/// The one of `windows` that `place` finds the item in, and where. None when
/// that is several, as for a button of a toolbar below an open menu: nothing
/// says which of them has the item.
pub(crate) fn only<W: Copy + PartialEq>(
    windows: impl IntoIterator<Item = W>,
    place: impl Fn(W) -> Option<isize>,
) -> Option<(W, isize)> {
    let mut found = None;
    for window in windows {
        match (place(window), found) {
            (Some(at), None) => found = Some((window, at)),
            (Some(_), Some((other, _))) if other != window => return None,
            (Some(_) | None, _) => {}
        }
    }
    found
}

/// The click that does `action` on `element` of `window`, as it was just
/// read; None for one that is UI Automation's to do. `popups` lists the
/// windows that may be a menu open with the element's window.
pub(crate) fn of(
    reader: &TreeReader,
    element: &IUIAutomationElement,
    window: HWND,
    action: &ElementAction,
    wait: Duration,
    popups: impl FnOnce() -> Vec<HWND>,
) -> result::Result<Option<Click>, Failed> {
    let offers = tree::properties(element)?;
    let offered = match action {
        ElementAction::Press => act::press(&offers).is_some(),
        ElementAction::Toggle => offers.toggle.is_some(),
        // A click on the chosen one is another click to its app.
        ElementAction::Select => offers.selected == Some(false),
        ElementAction::Focus
        | ElementAction::SetValue(_)
        | ElementAction::Scroll { .. }
        | ElementAction::Expand
        | ElementAction::Collapse => false,
    };
    if !offered {
        return Ok(None);
    }
    let click = |to: HWND, messages| Click::new(to, messages, wait);
    let own = cache::number(element, UIA_NativeWindowHandlePropertyId).unwrap_or(0);
    let own = HWND(own as isize as *mut _);
    if !own.is_invalid() {
        return Ok(begins(&class(own), BUTTON).then(|| click(own, vec![(BM_CLICK, 0, 0)])));
    }
    // Told without a request to the app, so that a press in any other app
    // costs none. The `FrameworkId` of .NET Framework's menu items is not
    // that of Windows Forms.
    if !begins(&class(window), FORMS) {
        return Ok(None);
    }
    let (above, bar) = match reader.window_above(element) {
        Ok(Some(found)) => found,
        Err(error) if until_modal::timed_out(&error) => return Err(error.into()),
        Ok(None) | Err(_) => return Ok(None),
    };
    let role = |of| cache::number(of, UIA_ControlTypePropertyId).map(UIA_CONTROLTYPE_ID);
    let shown = cache::rectangle(element)?;
    let above = role(&above)?;
    if mapping::bounds(shown).is_none()
        || !clicks(role(element)?, above)
        || !begins(&class(bar), FORMS)
    {
        return Ok(None);
    }
    let (x, y) = (
        shown.left.midpoint(shown.right),
        shown.top.midpoint(shown.bottom),
    );
    if tables(above) && reader.shares(element, POINT { x, y })? {
        return Ok(None);
    }
    let menus = popups()
        .into_iter()
        .filter(|menu| begins(&class(*menu), FORMS));
    let found = only(once(bar).chain(menus), |window| place_in(window, x, y));
    Ok(found.filter(|found| bare(*found)).map(|(window, at)| {
        let [down, up] = clicked(at, Button::Left);
        click(window, vec![(WM_MOUSEMOVE, 0, at), down, up])
    }))
}

/// What Windows calls on the thread that sent a message, once the app has
/// answered it.
unsafe extern "system" fn answered(_: HWND, _: u32, _: usize, _: LRESULT) {
    LEFT.set(LEFT.get().saturating_sub(1));
}

impl Click {
    /// The same way to send for other `messages` that make an app do what it
    /// does on input: a key for a control (`dates`).
    pub(crate) fn new(to: HWND, messages: Vec<Message>, wait: Duration) -> Self {
        Self {
            to: to.0 as isize,
            messages,
            wait,
        }
    }

    /// Sends the click and waits until the app has done what it does on it.
    /// To be run on a thread of its own, which takes the answers.
    pub(crate) fn run(self) -> Result<()> {
        let to = HWND(self.to as *mut _);
        // Windows Forms does what a button does on `BM_CLICK` behind a dialog
        // as well, where a hand on a mouse reaches nothing.
        // SAFETY: a handle that names no window makes each call return
        // nothing.
        let takes = |window| unsafe { IsWindowEnabled(window) }.as_bool();
        // SAFETY: as above.
        if !takes(to) || !takes(unsafe { GetAncestor(to, GA_ROOT) }) {
            return Err(HRESULT(UIA_E_ELEMENTNOTENABLED as i32).into());
        }
        // A hung window would take the click when it takes messages again.
        crate::tree::hung::awake(to)?;
        LEFT.set(self.messages.len());
        for (message, w, l) in self.messages {
            // SAFETY: each message carries numbers alone, and a handle that
            // names no window makes the call fail.
            unsafe { SendMessageCallbackW(to, message, WPARAM(w), LPARAM(l), Some(answered), 0) }
                .map_err(|error| unsent(WIN32_ERROR::from_error(&error).unwrap_or_default()))?;
        }
        let until = Instant::now() + self.wait;
        while LEFT.get() > 0 {
            let rest = until.saturating_duration_since(Instant::now());
            if rest.is_zero() {
                return Err(HRESULT(UIA_E_TIMEOUT as i32).into());
            }
            let rest = u32::try_from(rest.as_millis()).unwrap_or(u32::MAX).max(1);
            let mut message = MSG::default();
            // SAFETY: the first call waits on no handle, and the second
            // fills `message`; an answer is taken while either runs.
            unsafe {
                MsgWaitForMultipleObjects(None, false, rest, QS_ALLINPUT);
                while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {}
            }
        }
        Ok(())
    }
}
