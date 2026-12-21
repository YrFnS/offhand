//! No message is posted to a thread that takes a modifier key as held. A
//! posted message carries no modifier: the app reads Ctrl, Alt, Shift and
//! Win from the key state of its own thread, so a key posted while that
//! state holds one arrives as a combination with it.
//!
//! What ran, on a desktop of offhand's own, with Edge 159 and a page that
//! notes every key it is given and the modifiers that came with it:
//!
//! - In 8 of 120 starts of the browser, the page got every character of
//!   the first text with Ctrl held, and put only the letters outside ASCII
//!   in the field. The person was at their keyboard in those runs.
//! - A thread that shares the input of the browser's (`AttachThreadInput`)
//!   reads the browser's key state. With Ctrl set down there and each lock
//!   key turned over, the page got `a`, `b`, Enter and Backspace each with
//!   Ctrl and with those locks, and Ctrl with Backspace emptied the field.
//! - Once that thread let go, the page got its keys with no modifier and
//!   with the keyboard's real locks: the state set was gone, and what took
//!   its place was the keyboard's own. So a share that is let go leaves the
//!   app with the keys the person holds at that moment, and with no other.
//!   Nothing else gives a desktop without input a key up.
//!
//! So before every post the app's thread is shared with and let go, which
//! gives it the keyboard's state, and then shared with once more to read
//! what it took. A modifier that reads as held then is one the person
//! holds, and the look is repeated until it is up, for `RELEASE_WAIT` at
//! most. Nothing is set: what a share sets does not outlive it.
//!
//! Both threads are on the agent's own desktop, as Windows requires of a
//! share. No thread of the person's desktop is touched, and no key is sent.
//!
//! Not run: a person holding a modifier, which no test may do for them.
//! That the keyboard's state replaces the thread's is read from the lock
//! keys above. Still open: a modifier that goes down between the last look
//! and the app taking the message.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardState, VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
    VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

/// Every key an app reads as a modifier: either side of each, and the
/// codes that stand for both sides.
const MODIFIERS: [VIRTUAL_KEY; 11] = [
    VK_SHIFT,
    VK_CONTROL,
    VK_MENU,
    VK_LSHIFT,
    VK_RSHIFT,
    VK_LCONTROL,
    VK_RCONTROL,
    VK_LMENU,
    VK_RMENU,
    VK_LWIN,
    VK_RWIN,
];

/// How long a post waits for the person to let a modifier go.
// shortcut: a constant, since no run held one; make it a setting when a
// person's way of typing refuses lines that should have run.
const RELEASE_WAIT: Duration = Duration::from_secs(1);

/// Whether the key state `keys` (one byte for each key, its top bit set
/// when the key is down) holds a modifier down. A lock that is on is not
/// a key held.
pub(crate) fn held(keys: &[u8; 256]) -> bool {
    let down = |key: &VIRTUAL_KEY| keys[usize::from(key.0)] & 0x80 != 0;
    MODIFIERS.iter().any(down)
}

/// Ok once a look says that no modifier is held. Each `look` shares the
/// app's thread, reads its key state and lets go; the first is not asked
/// what it read, since its letting go is what gives the thread the
/// keyboard's state. `refused` when a modifier still reads as held after
/// `wait`; a look that fails ends the wait.
pub(crate) fn settled(
    mut look: impl FnMut() -> Result<bool, Error>,
    wait: Duration,
) -> Result<(), Error> {
    look()?;
    let started = Instant::now();
    loop {
        if !look()? {
            return Ok(());
        }
        if started.elapsed() >= wait {
            return Err(Error::new(
                ErrorCode::Refused,
                "the app this goes to takes a modifier key (Ctrl, Alt, Shift or Win) as held, \
                 as it does while the person holds one, so a key posted now would arrive as a \
                 combination with it. Nothing was posted. Run the line again",
            ));
        }
        sleep(Duration::from_millis(10));
    }
}

/// `refused` unless the thread of `to`, the window a message is about to
/// be posted to, is shown to hold no modifier key.
pub(crate) fn plain(to: HWND) -> Result<(), Error> {
    // SAFETY: both calls take their arguments by value; a handle that names
    // no window gives thread 0, which no thread can share input with.
    let (me, thread) = unsafe { (GetCurrentThreadId(), GetWindowThreadProcessId(to, None)) };
    settled(|| look(me, thread), RELEASE_WAIT)
}

/// Shares the input of `thread` with `me`, the calling thread, reads the
/// key state they then have in common, and lets go.
fn look(me: u32, thread: u32) -> Result<bool, Error> {
    let unread = || {
        Error::new(
            ErrorCode::Refused,
            "offhand could not read which keys the app this goes to takes as held, so nothing \
             shows that a posted key would arrive without a modifier. Nothing was posted",
        )
    };
    // SAFETY: the call takes its arguments by value, and fails for a thread
    // that is gone, has no queue, or is on another desktop.
    if !unsafe { AttachThreadInput(me, thread, true) }.as_bool() {
        return Err(unread());
    }
    let mut keys = [0u8; 256];
    // SAFETY: `keys` is the 256 bytes the call writes.
    let read = unsafe { GetKeyboardState(&mut keys) };
    // SAFETY: as for the call above. Let go whatever was read.
    let let_go = unsafe { AttachThreadInput(me, thread, false) }.as_bool();
    if read.is_err() || !let_go {
        return Err(unread());
    }
    Ok(held(&keys))
}
