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
//! platform admits only a window which that desktop listed, or one which
//! such a window owns at that moment (`platform::owned`), and every
//! message goes to that window or to one inside it, by its root (`held`),
//! or the call is `refused` and nothing is posted.
//!
//! - A click is its button's down and up to the innermost window at the
//!   point, in that window's client coordinates. A point on a window's frame
//!   (a title bar, a border) is `unsupported`, but on an item of a classic
//!   menu bar, whose menu it opens (see `click`). The wheel is a message for
//!   each notch. The second click of a double click, and each part of a
//!   drag, is a call of its own (see `drag`).
//! - Text is one `WM_CHAR` for each UTF-16 unit, so a character outside
//!   the first 65536 is two. A line break is the Enter key.
//! - A key is `WM_KEYDOWN` and `WM_KEYUP` with the key's code. The app's
//!   own message loop turns the first into the character, if the key has
//!   one. No message changes the keyboard state an app reads a modifier
//!   from, so nothing is posted while that state holds one (see `plain`), and
//!   a key or a click with one is posted while the state is shared and holds
//!   it (see `combination`).
//! - Text and keys go to the window that is the element itself
//!   (UI Automation's native window handle). An element with none is
//!   drawn by a parent window, as the controls of WPF and of a web page
//!   are. For an element of a page, where a run showed that a key posted
//!   to that parent reaches the element once it has the keyboard inside
//!   it, the element is asked to take it before every call and the keys
//!   go to the session's window (see `drawn`). For a text field of WPF it
//!   is asked before every character and key (see `wpf`), and so is an
//!   element of WinUI 3, whose keys go to the one window inside the
//!   session's that takes them (see `winui`). Anywhere else, a browser's
//!   own controls among them, it is `unsupported` and not a guess. Core posts
//!   for an element of a page only at an address `open` goes to unasked,
//!   which `page_of` reads for it.
//!
//! Every message of one call is laid out before the first is posted, so
//! a call that cannot be laid out whole posts nothing. Posting returns when
//! Windows has queued the message, and for text and a key once the app took it
//! (`keys_taken`), so an accessibility action after them finds them there. The
//! app may ignore them. Windows holds 10 000 posted messages for one thread;
//! when that is full the post is tried again, for `QUEUE_WAIT` at most.
//!
//! Nothing is posted to a window that Windows calls hung (`tree::hung`): it
//! would wait in the queue until the app takes messages again. The moves and
//! the release of a drag whose button is down are posted all the same.
//!
//! What the mouse did in which app is in `tests/own_mouse*.rs`. What ran
//! with text, on Character Map (`tests/own_input.rs`): its field took
//! every character of 200 and of 2 000, with letters outside ASCII and
//! outside the first 65536: about 1 000 characters a second for the 200
//! and 350 to 400 for the 2 000, since the field is slower the more text
//! it already holds. Asking for the element's
//! window before each call waits for an app that is still busy with the
//! call before, so the text was whole at the first read after the line.
//! At 10 000 characters that field takes minutes: UI Automation gave up on
//! it after 6 200 and the line ended `io`.

use std::cell::Cell;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::Modifiers;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{DragPart, Posted};
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_INVALID_WINDOW_HANDLE, ERROR_NOT_ENOUGH_QUOTA, HWND, LPARAM, WPARAM,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, PostMessageW, WM_LBUTTONUP, WM_MBUTTONUP, WM_RBUTTONUP,
};

use crate::tree::{TreeReader, hung};

pub(crate) mod click;
pub(crate) use click::{clicked, is_menu, is_wpf, place_in};
#[cfg(test)]
mod click_tests;
mod combination;
#[cfg(test)]
mod combination_tests;
mod drag;
pub(crate) use drag::Pressed;
#[cfg(test)]
mod drag_tests;
mod to_page;
pub(crate) use to_page::post_to;
mod drawn;
pub(crate) use drawn::page_of;
#[cfg(test)]
mod drawn_tests;
mod field;
mod keys;
pub(crate) use keys::{pressed, typed};
mod plain;
#[cfg(test)]
mod plain_tests;
mod winui;
#[cfg(test)]
mod winui_tests;
mod wpf;
#[cfg(test)]
mod wpf_tests;

/// How long a post waits for room in a full message queue.
// Fixed: Windows holds 10,000 messages in a queue, so an app that makes no
// room in this time has stopped reading them, and a longer wait would only
// say so later. No run has filled a queue.
const QUEUE_WAIT: Duration = Duration::from_secs(2);

/// One message: its number, `wParam` and `lParam`.
pub(crate) type Message = (u32, usize, isize);

fn error(code: ErrorCode, why: impl Into<String>) -> Error {
    Error::new(code, why)
}

/// What the agent's own desktop holds (`own`), and `unsupported` when the
/// platform works on the person's: the first thing `Platform::post` asks.
pub(crate) fn only_there<T>(own: Option<T>) -> Result<T, Error> {
    own.ok_or_else(|| {
        error(
            ErrorCode::Unsupported,
            "window messages are posted on the agent's own desktop only; on the person's \
             desktop, drive mode posts real input",
        )
    })
}

/// Posts `what` to `window`, which is on the agent's own desktop, or to a
/// window inside it. `admitted` says whether it is still the listed one: if
/// not, nothing is posted but the release that a drag owes the window its
/// button went down in, which `dragging` keeps (`drag`).
pub(crate) fn post(
    reader: &TreeReader,
    window: HWND,
    admitted: Result<(), Error>,
    what: &Posted,
    dragging: &Cell<Pressed>,
) -> Result<(), Error> {
    post_held(
        reader,
        window,
        admitted,
        (what, Modifiers::default()),
        dragging,
    )
}

/// `post`, with `held` down for the app while it takes the messages.
fn post_held(
    reader: &TreeReader,
    window: HWND,
    admitted: Result<(), Error>,
    (what, held): (&Posted, Modifiers),
    dragging: &Cell<Pressed>,
) -> Result<(), Error> {
    use DragPart::{LetGo, Release};
    let owed = matches!(
        what,
        Posted::Drag {
            part: Release | LetGo,
            ..
        }
    );
    if !owed {
        admitted?;
    }
    if let Posted::Text { to, .. } | Posted::Key { to, .. } = what {
        // Before the element is asked which window it is.
        told(reader.awake(*to))?;
    }
    // Laid out first: nothing is asked of an app for a call that would
    // post nothing.
    let (to, messages) = match what {
        Posted::Click {
            x,
            y,
            button,
            double,
        } => {
            let (to, messages) = click::click(window, (*x, *y), *button, *double)?;
            (to, messages)
        }
        Posted::Wheel {
            x,
            y,
            direction,
            amount,
        } => {
            let (to, messages) = click::wheel(window, (*x, *y), *direction, *amount)?;
            // Before UI Automation is asked what is there.
            awake(window, to)?;
            click::turns(reader.wheel_chooses(*x, *y))?;
            (to, messages)
        }
        Posted::Drag { x, y, part } => return drag::post(window, (*x, *y), *part, dragging),
        Posted::Text { to, text } => {
            return field::post(reader, window, *to, (&typed(text)?, held));
        }
        Posted::Key { to, key } => {
            return field::post(reader, window, *to, (&pressed(*key)?, held));
        }
        Posted::Held { modifiers, what } => {
            let held = held.with(*modifiers);
            return post_held(reader, window, Ok(()), (what, held), dragging);
        }
    };
    queued(window, to, (&messages, held), || Ok(()))
}

/// `io` when Windows calls `window` hung, or `to` inside it (`hung`): a
/// message would wait in its queue, and be acted on when nobody looks.
fn awake(window: HWND, to: HWND) -> Result<(), Error> {
    told(hung::awake(window).and_then(|()| hung::awake_inside(to)))
}

/// What `hung` answered, as an error of a post.
fn told(asked: windows::core::Result<()>) -> Result<(), Error> {
    asked.map_err(|hung| hung::said(&hung).unwrap_or_else(|| error(ErrorCode::Io, hung.message())))
}

/// Queues `messages` for the window `to`, behind `awake` and `guarded`:
/// every post but the moves and the release of a drag, whose press went
/// through here, so a button that is down comes up in a hung window too.
/// With modifiers, the app has taken them by the time this returns.
pub(crate) fn queued(
    window: HWND,
    to: HWND,
    (messages, with): (&[Message], Modifiers),
    hold: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    awake(window, to)?;
    let post = |message| put(window, to, message);
    guarded(
        || plain::plain(to),
        hold,
        || {
            if with.is_empty() {
                return send(messages, post);
            }
            combination::send_held(to, with, messages, post)
        },
    )
}

/// Queues one message for the window `to`, which must be `window` or inside
/// it at that moment: a call can wait for a key or for room in the queue. A
/// button that comes up was pressed there, so that message goes all the same.
pub(crate) fn put(window: HWND, to: HWND, (message, w, l): Message) -> windows::core::Result<()> {
    let release = matches!(message, WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP);
    // SAFETY: a handle that names no window makes the call return null.
    if !release && !held(unsafe { GetAncestor(to, GA_ROOT) }, window) {
        let left = "the window it goes to is no longer the session's window or inside it";
        let gone = ERROR_INVALID_WINDOW_HANDLE.to_hresult();
        return Err(windows::core::Error::new(gone, left));
    }
    // SAFETY: the call takes its arguments by value; a handle that names no
    // window makes it fail.
    unsafe { PostMessageW(Some(to), message, WPARAM(w), LPARAM(l)) }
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
             the bar of a browser and whatever is no text field of a WPF app, and \
             nothing shows that a key posted to that window reaches the element. Nothing was \
             posted. What works instead: `set #N \"text\"` fills a field that lists `set`, and \
             `open \"https://...\"` goes to a web address",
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
