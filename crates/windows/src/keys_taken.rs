//! Whether an app has taken the keys that were posted or typed for it.
//!
//! A key waits in its app's queue, and what the app is asked for in another
//! way goes past it: a message that is sent (`SendMessage`), which is how an
//! accessibility action reaches most apps, is answered before one that was
//! posted, and a window that opens meanwhile takes the keys that were typed
//! for the one before it. So who goes on after a key waits until it was
//! taken.
//!
//! Windows does not say when that is. But an app answers a sent message only
//! while it asks for its next one, and before it is given a posted message or
//! a key. So between two answers to a message that asks for nothing
//! (`WM_NULL`) it has taken one thing from its queue, and is done with it: an
//! app that is busy with a key gives the second answer once it is not, or
//! once a dialog that the key opened asks for messages itself. As many answers
//! as things were posted, and a few more, with a rest before each, have it
//! take all of those. The few more are for the character that an app makes of
//! a key, and for messages of its own; an app that has more of those waiting
//! can be told too early.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{InputEvent, InputKey};
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_INVALID_WINDOW_HANDLE, GetLastError, HWND, LPARAM, WPARAM,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_NULL,
};

use crate::platform::menu::thread_of;

/// The rest before each question, in which an app comes to what is in its
/// queue. With none an app answered several in turn and took nothing between:
/// of 100 characters it had taken 74 after 104 answers (under Wine).
const REST: Duration = Duration::from_millis(1);

/// How many answers follow those for what was posted, and those for a key
/// typed for the window in front, where each costs its rest: that the app
/// asks for messages, that it is done with the key, and with its character.
const MORE: usize = 4;
const TYPED: usize = 3;

/// How long the app in front is given to take a typed key.
// shortcut: a constant, and an app that is busy for longer has the rest of
// the line refused; make it a setting when one is met that is.
const LATE: Duration = Duration::from_secs(3);

/// How long an app that was busy then is given to show that it no longer is.
const NOW: Duration = Duration::from_millis(50);

/// Whether an app answered a message that asks for nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    Came,
    /// Not in the time it was given.
    Late,
    /// Windows does not let offhand ask, or the window is gone: nothing says
    /// what its app does.
    Unknown,
}

/// What the app of `to` answers within `wait`.
pub(crate) fn asked(to: HWND, wait: Duration) -> Answer {
    let millis = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX).max(1);
    // SAFETY: the message has no pointer in it, and none is given for its
    // answer; a handle that names no window makes the call fail. The last
    // error is read right after it.
    unsafe {
        let (w, l, flags) = (WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG);
        if SendMessageTimeoutW(to, WM_NULL, w, l, flags, millis, None).0 != 0 {
            return Answer::Came;
        }
        match GetLastError() {
            ERROR_ACCESS_DENIED | ERROR_INVALID_WINDOW_HANDLE => Answer::Unknown,
            _ => Answer::Late,
        }
    }
}

/// `Came` once `asked`, called with the time that is left of `wait`, says it
/// `rounds` times with a rest before each, and else the first other answer.
pub(crate) fn answered(
    rounds: usize,
    mut asked: impl FnMut(Duration) -> Answer,
    wait: Duration,
) -> Answer {
    let began = Instant::now();
    for _ in 0..rounds {
        sleep(REST);
        let left = wait.saturating_sub(began.elapsed());
        if left.is_zero() {
            return Answer::Late;
        }
        match asked(left) {
            Answer::Came => {}
            other @ (Answer::Late | Answer::Unknown) => return other,
        }
    }
    Answer::Came
}

/// `answered`, for `posted` messages in the queue of the app of `to`.
pub(crate) fn posted(to: HWND, posted: usize, wait: Duration) -> Answer {
    answered(posted + MORE, |left| asked(to, left), wait)
}

/// The window the keyboard is in: the one of the window in front that has the
/// focus, whose thread is not always that one's.
fn keyboard() -> Option<HWND> {
    // SAFETY: the call takes no argument.
    let front = unsafe { GetForegroundWindow() };
    let focus = thread_of(front).unwrap_or_default().hwndFocus;
    [focus, front]
        .into_iter()
        .find(|window| !window.is_invalid())
}

/// Whether the app in front was still busy with the last key when `LATE` was
/// over. The input it is about is that of the whole process.
static BUSY: AtomicBool = AtomicBool::new(false);

/// Sends `event`, real input, through `send`. After a character, and after a
/// key that went up, it returns once the app in front has taken it, or when
/// `LATE` is over. The next key is `io` and not sent while the app is still
/// busy then: a dialog that opens by that time would take it. So core, which
/// looks at the window in front before each key, sees such a dialog first. The
/// mouse, and a key that goes up, are never held back.
pub(crate) fn typing(
    event: &InputEvent,
    send: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    let front = |rounds, wait| {
        let asks = |to| answered(rounds, |left| asked(to, left), wait);
        keyboard().map_or(Answer::Unknown, asks)
    };
    paced(event, &BUSY, front, send)
}

/// `typing`, with where it is noted that the app is `busy`, and what the app
/// in front answers when it is `asked` so often within so long.
pub(crate) fn paced(
    event: &InputEvent,
    busy: &AtomicBool,
    asked: impl Fn(usize, Duration) -> Answer,
    send: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    let goes_down = matches!(event, InputEvent::Text(_) | InputEvent::KeyDown(_));
    if goes_down && busy.load(Ordering::Relaxed) {
        let still = asked(1, NOW) == Answer::Late;
        busy.store(still, Ordering::Relaxed);
        if still {
            return Err(Error::new(
                ErrorCode::Io,
                format!(
                    "the app in front has been busy with the last key for more than {} seconds, \
                     and may be opening a window that would take the next, so the rest was not \
                     typed; observe again",
                    LATE.as_secs()
                ),
            ));
        }
    }
    send()?;
    if matches!(
        event,
        InputEvent::Text(_) | InputEvent::KeyUp(InputKey::Key(_))
    ) {
        busy.store(asked(TYPED, LATE) == Answer::Late, Ordering::Relaxed);
    }
    Ok(())
}
