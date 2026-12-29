//! A window that Windows calls hung is asked nothing and sent nothing.
//!
//! Windows calls a window hung some 5 s after its thread last took a
//! message, and says so without the app (`IsHungAppWindow`). UI Automation
//! then answers for an element of a Win32 window at once, and without the
//! app too. Measured on a button and on a text field: the element reads
//! with no name, so one that has none reads as it did; a press of it is
//! answered as done, and reaches the app when that takes messages again; a
//! set of it ends as one that the app did not answer in time, though
//! nothing went to the app. A message that gives up on a hung window fails
//! at once as well, as if its time had passed, and a read of all of the
//! window waited for the app in its first request. A message that is posted
//! waits in the queue, and the app acts on it when it takes messages again.
//!
//! A window inside another can hang alone, when another thread of the app
//! made it: Windows then calls that window hung and every window inside
//! it, and not the window they are in. Its elements read with no name in
//! the same way, alone and in a read of all of the window.
//!
//! So Windows is asked first, about the window a call is for and about the
//! window inside it that the call would reach: the window an element is, or
//! the nearest above it, as the read of all of the window last showed it;
//! the window that has the keyboard, for the element that has it, and the
//! one at the point, for what is at a point, when it is inside. One that is
//! hung fails the call with an error of its own. Input is not posted to one
//! either (`post`), but the moves and the release of a drag whose button is
//! down: that button comes up.
//!
//! A read of all of a window fails for a hung window, and so do a read of
//! what moved in it and a picture of it. For a hung window inside, the read
//! lists one element in its place and nothing of what is in it
//! (`leave_out`), whatever UI Automation answered for that window, so the
//! rest of the window is read and acted on as ever, and a read of that
//! element or an action on it says why. Where UI Automation gave no element
//! of that window, the handle of the one in its place names nothing once
//! the window answers. Each question is one call that no app answers, of
//! 0.4 µs. What a page shows has no window of its own, so a page that hangs
//! in a browser that answers is not told of.

use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::{ERROR_APP_HANG, HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GA_PARENT, GetAncestor, InternalGetWindowText, IsChild, IsHungAppWindow,
    IsWindowVisible,
};
use windows::core::{BOOL, Error, HRESULT, Result};

use super::Kept;
use crate::window_list;

/// What a call fails with for a window that Windows calls hung.
const HUNG: HRESULT = ERROR_APP_HANG.to_hresult();
/// The same for a window inside the one the call is for. No call of
/// Windows fails with it: the bit of a program's own codes is set.
const INSIDE: HRESULT = HRESULT(HUNG.0 | 0x2000_0000);

fn hung(window: HWND) -> bool {
    // SAFETY: the call takes the handle by value, whatever it names.
    unsafe { IsHungAppWindow(window) }.as_bool()
}

/// Fails for a window that Windows calls hung, and for no other: one that
/// is gone is told of by the request that follows.
pub(crate) fn awake(window: HWND) -> Result<()> {
    if hung(window) {
        return Err(HUNG.into());
    }
    Ok(())
}

/// `awake` for `inner`, a window inside the one a call is for, or none.
pub(crate) fn awake_inside(inner: HWND) -> Result<()> {
    if hung(inner) {
        return Err(INSIDE.into());
    }
    Ok(())
}

/// `awake_inside` for `inner` when it is a window inside `window`, and no
/// failure for any other: the one at a point or with the keyboard can be
/// another window's.
pub(crate) fn awake_within(window: HWND, inner: HWND) -> Result<()> {
    // SAFETY: the call takes both handles by value, whatever they name.
    if unsafe { IsChild(window, inner) }.as_bool() {
        return awake_inside(inner);
    }
    Ok(())
}

/// What a read of all of a window lists for `inner`, a window inside it
/// that Windows calls hung, in place of its element and of all below it
/// (`placed`). None for a window that is not hung, and for `above`, the
/// nearest window above, which the read of what is above answered for.
pub(super) fn unread(handle: ElementHandle, (inner, above): (HWND, HWND)) -> Option<RawElement> {
    (inner != above && hung(inner)).then(|| placed(handle, inner))
}

/// The element that stands for the hung window `inner`: its title and its
/// place as Windows holds them, with nothing to act on, and the mark of a
/// text that was not read.
fn placed(handle: ElementHandle, inner: HWND) -> RawElement {
    let mut title = [0_u16; 256];
    // No message goes to a window for this one, of whatever process it is.
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { InternalGetWindowText(inner, &mut title) };
    let title = &title[..usize::try_from(length).unwrap_or(0).min(title.len())];
    let mut unread = RawElement::new(handle, Role::Group, String::from_utf16_lossy(title));
    unread.state.enabled = false;
    unread.state.text_unread = true;
    let place = window_list::bounds(inner);
    unread.bounds = Some(place).filter(|place| place.width > 0 && place.height > 0);
    unread
}

/// The hung window inside `top` that `inner`, a hung window, is or is
/// inside, with no hung window above it.
fn outermost(top: HWND, mut inner: HWND) -> HWND {
    loop {
        // SAFETY: a handle that names no window makes the call return null.
        let above = unsafe { GetAncestor(inner, GA_PARENT) };
        if above == top || !hung(above) {
            return inner;
        }
        inner = above;
    }
}

/// The windows inside `top` that show and that Windows calls hung: one
/// question to Windows for each window inside, and none to an app.
fn inside(top: HWND) -> Vec<HWND> {
    unsafe extern "system" fn ask(inner: HWND, found: LPARAM) -> BOOL {
        // SAFETY: the first call takes the handle by value.
        if unsafe { IsWindowVisible(inner) }.as_bool() && hung(inner) {
            // SAFETY: `found` is the pointer `inside` gave `EnumChildWindows`,
            // which calls back only on that thread and before it returns.
            unsafe { (*(found.0 as *mut Vec<HWND>)).push(inner) };
        }
        true.into()
    }

    let mut found = Vec::new();
    // SAFETY: `ask` turns the parameter back into `found`, which outlives
    // the call.
    _ = unsafe { EnumChildWindows(Some(top), Some(ask), LPARAM(&raw mut found as isize)) };
    found
}

/// Makes `root`, a read of all of the window `top`, hold one element for
/// each hung window inside (`placed`) and nothing of what is in one,
/// whatever UI Automation answered for it: the first element of such a
/// window becomes that one, and any other goes. One that it answered
/// nothing for is put under `root`. `live` keeps the elements of `root`,
/// the first of them under the handle `first`.
pub(super) fn leave_out(top: HWND, root: &mut RawElement, first: u64, live: &mut Vec<Kept>) {
    let mut done = Vec::new();
    within(root, (top, top), (first, live), &mut done);
    for inner in inside(top) {
        let hung = outermost(top, inner);
        let Some(whole) = live.first().filter(|_| !done.contains(&hung)) else {
            continue;
        };
        done.push(hung);
        let handle = ElementHandle(first + live.len() as u64);
        // No element of the hung window is at hand, so that of the window
        // stands in, and the handle names nothing once the hung one answers
        // (`TreeReader::kept`): nothing is read of or done to the window
        // under it.
        let (element, password) = (whole.element.clone(), false);
        live.push(Kept {
            element,
            password,
            window: hung,
            stands_in: true,
        });
        root.children.push(placed(handle, hung));
    }
}

/// `leave_out` for what is below `element`, whose window is `above`.
fn within(
    element: &mut RawElement,
    (top, above): (HWND, HWND),
    (first, live): (u64, &mut [Kept]),
    done: &mut Vec<HWND>,
) {
    for mut child in std::mem::take(&mut element.children) {
        let at = usize::try_from(child.handle.0.wrapping_sub(first)).ok();
        let window = at.and_then(|at| live.get(at)).map(|kept| kept.window);
        // Windows is asked only where a window begins.
        match (
            at,
            window.filter(|window| *window != above && hung(*window)),
        ) {
            (Some(at), Some(inner)) => {
                let hung = outermost(top, inner);
                if !done.contains(&hung) {
                    done.push(hung);
                    live[at].window = hung;
                    element.children.push(placed(child.handle, hung));
                }
            }
            _ => {
                within(
                    &mut child,
                    (top, window.unwrap_or(above)),
                    (first, live),
                    done,
                );
                element.children.push(child);
            }
        }
    }
}

/// The `io` error for what a function of this module failed with, and
/// None for any other.
pub(crate) fn said(error: &Error) -> Option<offhand_core::error::Error> {
    let which = match error.code() {
        HUNG => "the window",
        INSIDE => "a window inside the window",
        _ => return None,
    };
    let said = format!(
        "{which} is not answering Windows, which calls it hung; nothing was asked of its app \
         and nothing was sent to it"
    );
    Some(offhand_core::error::Error::new(ErrorCode::Io, said))
}
