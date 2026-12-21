//! Posted input: a click, typed text and a plain key as window messages,
//! for the agent's own desktop, where `SendInput` is refused and there is
//! no pointer and no keyboard focus to give.
//!
//! A message is posted to one window's queue (`PostMessageW`). Windows
//! does not keep desktops apart for posted messages: in a run, a thread
//! that had joined a second desktop posted to hidden windows of the first,
//! of its own process and of another, and 4 of 4 arrived, though the
//! documentation says otherwise. So the checks of the handle are the whole
//! protection: `post` refuses anywhere but on the agent's own desktop, the
//! platform admits only a window which that desktop listed, and every
//! message goes to that window or to one inside it, by its root (`held`),
//! or the call is `refused` and nothing is posted.
//!
//! - A click is `WM_LBUTTONDOWN` and `WM_LBUTTONUP` to the innermost
//!   window at the point, in that window's client coordinates. A point on
//!   a window's frame (a title bar, a border) is `unsupported`: the frame
//!   takes other messages, which were not tried.
//! - Text is one `WM_CHAR` for each UTF-16 unit, so a character outside
//!   the first 65536 is two. A line break is the Enter key.
//! - A key is `WM_KEYDOWN` and `WM_KEYUP` with the key's code. The app's
//!   own message loop turns the first into the character, if the key has
//!   one. No message changes the keyboard state an app reads a modifier
//!   from, so no key is posted with one, and none is posted while that
//!   state holds one (see `plain`).
//! - Text and keys go to the window that is the element itself
//!   (UI Automation's native window handle). An element with none is
//!   drawn by a parent window, as the controls of WPF and of a web page
//!   are. For an element of a page, where a run showed that a key posted
//!   to that parent reaches the element once it has the keyboard inside
//!   it, the element is asked to take it before every call and the keys
//!   go to the session's window (see `drawn`); anywhere else, a browser's
//!   own controls among them, it is `unsupported` and not a guess. Core
//!   posts for an element of a page only at an address `open` goes to
//!   unasked, which `page_of` reads for it.
//!
//! Every message of one call is laid out before the first is posted, so
//! a call that cannot be laid out whole posts nothing. Posting returns
//! when Windows has queued the message: the app has not answered, and may
//! ignore it. Windows holds 10 000 posted messages for one thread; when
//! the queue is full the post is tried again, for `QUEUE_WAIT` at most.
//!
//! What ran, on Character Map (`tests/own_input.rs`): its text field took
//! every character of 200 and of 2 000, with letters outside ASCII and
//! outside the first 65536: about 1 000 characters a second for the 200
//! and 350 to 400 for the 2 000, since the field is slower the more text
//! it already holds. Asking for the element's
//! window before each call waits for an app that is still busy with the
//! call before, so the text was whole at the first read after the line.
//! At 10 000 characters that field takes minutes: UI Automation gave up on
//! it after 6 200 and the line ended `io`.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{ElementHandle, Posted};
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_NOT_ENOUGH_QUOTA, HWND, LPARAM, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Accessibility::IUIAutomationElement;
use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_VSC, MapVirtualKeyW};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetClientRect, IsWindowVisible, PostMessageW, WM_CHAR, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WindowFromPoint,
};

use crate::tree::TreeReader;

mod drawn;
pub(crate) use drawn::page_of;
#[cfg(test)]
mod drawn_tests;
mod plain;
#[cfg(test)]
mod plain_tests;

/// How long a post waits for room in a full message queue.
// shortcut: a constant, since no run filled a queue; make it a setting
// when an app is met that reads its messages slower than this allows.
const QUEUE_WAIT: Duration = Duration::from_secs(2);

/// The `wParam` of a mouse message while the left button is down.
const LEFT_DOWN: usize = 1;

/// One message: its number, `wParam` and `lParam`.
pub(crate) type Message = (u32, usize, isize);

fn error(code: ErrorCode, why: impl Into<String>) -> Error {
    Error::new(code, why)
}

/// `unsupported` unless the platform works on the agent's own desktop
/// (`on_own`): the first thing `Platform::post` asks.
pub(crate) fn only_there(on_own: bool) -> Result<(), Error> {
    if on_own {
        return Ok(());
    }
    Err(error(
        ErrorCode::Unsupported,
        "window messages are posted on the agent's own desktop only; on the person's desktop, \
         drive mode posts real input",
    ))
}

/// Posts `what` to `window`, which the caller has checked is the listed
/// one and on the agent's own desktop, or to a window inside it.
pub(crate) fn post(reader: &TreeReader, window: HWND, what: &Posted) -> Result<(), Error> {
    // Laid out first: nothing is asked of an app for a call that would
    // post nothing.
    let (to, messages, hold) = match what {
        Posted::Click { x, y } => {
            let (to, messages) = click(window, *x, *y)?;
            (to, messages, None)
        }
        Posted::Text { to, text } => {
            let messages = typed(text)?;
            let (to, hold) = own_window(reader, window, *to)?;
            (to, messages, hold)
        }
        Posted::Key { to, key } => {
            let messages = pressed(*key)?.to_vec();
            let (to, hold) = own_window(reader, window, *to)?;
            (to, messages, hold)
        }
    };
    let auto_set_focus_off = reader.auto_set_focus_off();
    queued(to, &messages, || {
        hold.map_or(Ok(()), |element| drawn::hold(element, auto_set_focus_off))
    })
}

/// Queues `messages` for the window `to`: the one place a message is
/// posted, for a click as for a text and a key, behind `guarded`.
pub(crate) fn queued(
    to: HWND,
    messages: &[Message],
    hold: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    let post = |(message, w, l)| {
        // SAFETY: the call takes its arguments by value; a handle that
        // names no window makes it fail.
        unsafe { PostMessageW(Some(to), message, WPARAM(w), LPARAM(l)) }
    };
    guarded(|| plain::plain(to), hold, || send(messages, post))
}

/// What every post goes through, in this order: `plain` shows that the app
/// takes no modifier as held (a click with Ctrl or Shift held is another
/// click), `hold` has the element of a page take the keyboard of its page,
/// last, so that its read is the newest thing known when `send` queues the
/// messages. The first that fails ends the call, and nothing is queued.
pub(crate) fn guarded(
    plain: impl FnOnce() -> Result<(), Error>,
    hold: impl FnOnce() -> Result<(), Error>,
    send: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    plain()?;
    hold()?;
    send()
}

/// What `live` holds when it is an element of `window`: `live` is the
/// window an element's handle was given out for, and what that handle
/// names. `stale_ref` for a handle no snapshot gave out, and for an element
/// of another window.
pub(crate) fn of_window<T>(live: Option<(HWND, T)>, window: HWND) -> Result<T, Error> {
    match live {
        Some((of, element)) if of == window => Ok(element),
        Some(_) | None => Err(error(
            ErrorCode::StaleRef,
            "the element the keys go to is not of the window's latest snapshot; observe again",
        )),
    }
}

/// True when `root`, the top-level window a message would end up in, is
/// `window`: the session's, which the platform has admitted.
pub(crate) fn held(root: HWND, window: HWND) -> bool {
    !root.is_invalid() && root == window
}

/// `own`, the window that is an element itself, when text and keys may be
/// posted to it: it is a window, and `root`, its top-level window, is
/// `window`. `unsupported` for an element with no window of its own, and
/// `refused` for a window that is not the session's or inside it.
pub(crate) fn receiver(own: HWND, root: HWND, window: HWND) -> Result<HWND, Error> {
    if own.is_invalid() {
        return Err(error(
            ErrorCode::Unsupported,
            "the element has no window of its own to post keys to: a parent window draws it, as \
             in a WPF app or the bar of a browser, and nothing shows that a key posted to that \
             window reaches the element. Nothing was posted. What works instead: `set #N \
             \"text\"` fills a field that lists `set`, and `open \"https://...\"` goes to a web \
             address",
        ));
    }
    if !held(root, window) {
        return Err(error(
            ErrorCode::Refused,
            "the window that is this element is not the session's window and not inside it, so \
             no keys were posted to it",
        ));
    }
    Ok(own)
}

/// What a call to an element's app that failed answers: what the element
/// is why of (`act::Failed`), or `io` with `what` as what could not be done.
fn uia(failed: windows::core::Error, what: &str) -> Error {
    match crate::act::Failed::from(failed) {
        crate::act::Failed::Element(code, why) => error(code, why),
        crate::act::Failed::Os(failed) => error(
            ErrorCode::Io,
            format!("UI Automation could not {what}: {failed}"),
        ),
    }
}

/// The element `to` of `window`'s latest snapshot, and the window it is.
fn named(
    reader: &TreeReader,
    window: HWND,
    to: ElementHandle,
) -> Result<(&IUIAutomationElement, HWND), Error> {
    let element = of_window(reader.live(to), window)?;
    // SAFETY: `element` is a live COM object, which is all the call needs.
    let own = unsafe { element.CurrentNativeWindowHandle() }
        .map_err(|failed| uia(failed, "say which window the element is"))?;
    Ok((element, own))
}

/// The window that takes the keys of the element `to` of `window`'s latest
/// snapshot: the window that is the element, or `window` itself for an
/// element of a page that it shows (`drawn`), with that element, which is
/// then to take the keyboard of its page before anything is posted.
fn own_window(
    reader: &TreeReader,
    window: HWND,
    to: ElementHandle,
) -> Result<(HWND, Option<&IUIAutomationElement>), Error> {
    let (element, own) = named(reader, window, to)?;
    if own.is_invalid()
        && let Some(page) = drawn::page(element)?
    {
        // Judged before anything is asked of the element. The keys go to
        // the session's window, as in every run.
        // SAFETY: a handle that names no window makes the call return null.
        let root = unsafe { GetAncestor(page.host, GA_ROOT) };
        // SAFETY: the call takes the handle by value, whatever it names.
        let on_desktop = unsafe { IsWindowVisible(root) }.as_bool();
        drawn::drawn_there(held(root, window), on_desktop, || page.listed(window))?;
        return Ok((window, Some(element)));
    }
    // SAFETY: a handle that names no window makes the call return null.
    let root = unsafe { GetAncestor(own, GA_ROOT) };
    Ok((receiver(own, root, window)?, None))
}

/// `refused` unless `top`, the top-level window that shows at the screen
/// point (`x`, `y`), is `window`.
pub(crate) fn shows(top: HWND, window: HWND, (x, y): (i32, i32)) -> Result<(), Error> {
    if held(top, window) {
        return Ok(());
    }
    Err(error(
        ErrorCode::Refused,
        format!(
            "the session's window is not what shows at the point ({x}, {y}): another window is \
             on top there, or none is there. No click was posted"
        ),
    ))
}

/// The two messages of a left click at `place`, a point in a window's
/// client area as `place` lays it out: the button goes down, held, then up.
pub(crate) const fn clicked(place: isize) -> [Message; 2] {
    [(WM_LBUTTONDOWN, LEFT_DOWN, place), (WM_LBUTTONUP, 0, place)]
}

/// The window that takes a click at the screen point (`x`, `y`), which
/// must be `window` or inside it, and the click's two messages.
fn click(window: HWND, x: i32, y: i32) -> Result<(HWND, Vec<Message>), Error> {
    // SAFETY: the first call takes the point by value and returns null
    // where no window is; a handle that names no window makes the second
    // return null.
    let (at, top) = unsafe {
        let at = WindowFromPoint(POINT { x, y });
        (at, GetAncestor(at, GA_ROOT))
    };
    shows(top, window, (x, y))?;
    let (mut point, mut client) = (POINT { x, y }, RECT::default());
    // SAFETY: each pointer is to a local the call fills, and `at` is the
    // window Windows just named.
    let read = unsafe {
        ScreenToClient(at, &raw mut point).as_bool() && GetClientRect(at, &raw mut client).is_ok()
    };
    match place(point, client).filter(|_| read) {
        Some(place) => Ok((at, clicked(place).to_vec())),
        None => Err(error(
            ErrorCode::Unsupported,
            format!(
                "the point ({x}, {y}) is on the frame of its window (a title bar, a border), \
                 which takes no posted click. No click was posted"
            ),
        )),
    }
}

/// The `lParam` of a mouse message at `point` of a window whose client
/// area is `client`: x in the low 16 bits and y in the next. None for a
/// point outside the client area.
pub(crate) fn place(point: POINT, client: RECT) -> Option<isize> {
    let inside = (0..client.right).contains(&point.x) && (0..client.bottom).contains(&point.y);
    inside.then_some(((point.y as isize) << 16) | (point.x as isize & 0xFFFF))
}

/// The messages that type `text`: one for each UTF-16 unit, and the Enter
/// key for a line break. `unsupported` for any other control character but
/// a tab, as for real input (`input::typed`).
pub(crate) fn typed(text: &str) -> Result<Vec<Message>, Error> {
    let mut messages = Vec::new();
    for character in text.chars() {
        match character {
            '\n' | '\r' => messages.extend(pressed(Key::Named(NamedKey::Enter))?),
            other if other.is_control() && other != '\t' => {
                return Err(error(
                    ErrorCode::Unsupported,
                    format!(
                        "a type line cannot send the control character {}; press its key with \
                         a key line",
                        offhand_core::text::escape(other)
                    ),
                ));
            }
            other => {
                let mut units = [0; 2];
                let units = other.encode_utf16(&mut units).iter();
                messages.extend(units.map(|unit| (WM_CHAR, usize::from(*unit), 1)));
            }
        }
    }
    Ok(messages)
}

/// The two messages of one press of `key`: down, then up. `unsupported`
/// for a key with no code (`input::code`).
pub(crate) fn pressed(key: Key) -> Result<[Message; 2], Error> {
    let (code, extended) = crate::input::code(key)?;
    // SAFETY: the call takes a key code and a kind by value.
    let scan = unsafe { MapVirtualKeyW(u32::from(code.0), MAPVK_VK_TO_VSC) };
    // One press, the key's scan code, and the mark of an extended key.
    let down = 1 | ((scan as isize & 0xFF) << 16) | (isize::from(extended) << 24);
    // The key was down, and goes up.
    let up = down | (0b11 << 30);
    let code = usize::from(code.0);
    Ok([(WM_KEYDOWN, code, down), (WM_KEYUP, code, up)])
}

/// Posts each of `messages` through `post`, in order. A full queue is
/// tried again until it has room or `QUEUE_WAIT` has passed; any other
/// failure ends the call there, and the error says how many were queued.
pub(crate) fn send(
    messages: &[Message],
    mut post: impl FnMut(Message) -> windows::core::Result<()>,
) -> Result<(), Error> {
    for (queued, message) in messages.iter().enumerate() {
        let started = Instant::now();
        let failed = loop {
            match post(*message) {
                Ok(()) => break None,
                Err(full)
                    if full.code() == ERROR_NOT_ENOUGH_QUOTA.to_hresult()
                        && started.elapsed() < QUEUE_WAIT =>
                {
                    sleep(Duration::from_millis(1));
                }
                Err(failed) => break Some(failed),
            }
        };
        if let Some(failed) = failed {
            let code = if failed.code() == ERROR_ACCESS_DENIED.to_hresult() {
                ErrorCode::PermissionMissing
            } else {
                ErrorCode::Io
            };
            return Err(error(
                code,
                format!(
                    "Windows queued {queued} of these {} messages and refused the next: {failed}",
                    messages.len()
                ),
            ));
        }
    }
    Ok(())
}
