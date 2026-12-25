//! Keys and clicks that an app is to take with a modifier held. A posted
//! message carries none: an app reads Ctrl, Shift and Alt from the key state
//! of its own thread. So that state is shared for the time of the press
//! (`AttachThreadInput`), the modifiers are set down in it
//! (`SetKeyboardState`), the messages are posted, and the state is put back
//! and the share ended once the app has taken them.
//!
//! What ran of this, before it was here: in a script on a desktop of
//! offhand's own, Ctrl+S posted so reached a Windows Forms and a WPF window
//! (Windows 11). `plain` has what else is known of a share: what is set in
//! one does not outlive it, and the app then has the keyboard's own state.
//!
//! Letting go. `Share` holds the state as it was and puts it back when it is
//! dropped, so a message that Windows refuses, an app that does not answer and
//! a panic all end with the modifiers up. If offhand itself ends, Windows ends
//! its thread's share.
//!
//! When the app has taken them. A share that ends too early is the danger: the
//! app would then take Ctrl+A as an A. Windows does not say when a posted
//! message was taken, but a sent one (`WM_NULL`) is answered only while the
//! app asks for its next message, and before it is given a posted one. So
//! two answers with a rest between them have the app take a posted message
//! in between, and `ROUNDS` more than were posted leave room for the character
//! that the app makes of a key and for some messages of its own. An app with more than that
//! waiting could still take the key late. So nothing is posted to an app that
//! does not answer to begin with, and one that is busy with the press keeps
//! the modifiers for `WAIT`.
//!
//! Both threads are on the agent's own desktop, as for `plain`: no thread of
//! the person's desktop is touched, and what they hold is not changed.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::Modifiers;
use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardState, SetKeyboardState, VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT,
    VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowThreadProcessId, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_KEYDOWN, WM_KEYUP,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDBLCLK, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_NULL, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use super::{Message, plain, send};

/// How long an app is given to answer at all before anything is posted.
const ANSWERS: Duration = Duration::from_secs(1);

/// How long an app is given to take the messages.
// shortcut: a constant, since an app is busy that long only with what the
// press started; make it a setting when one is met that takes keys later.
const WAIT: Duration = Duration::from_secs(5);

/// How many answers more than there are messages show that the app has taken
/// them (see the module's note), and the rest between two.
const ROUNDS: usize = 4;
const REST: Duration = Duration::from_millis(2);

/// The bits of a mouse message's `wParam` for Shift and Ctrl.
const MK_SHIFT: usize = 4;
const MK_CONTROL: usize = 8;

/// The bit of a key message's `lParam` that says Alt is down.
const ALT_DOWN: isize = 1 << 29;

/// `message`, a key's or a mouse button's, as Windows makes it while
/// `held` are down: with Alt alone a key's is a system key's.
pub(crate) const fn with(held: Modifiers, (message, w, l): Message) -> Message {
    match message {
        WM_KEYDOWN | WM_KEYUP if held.alt => {
            let system = match message {
                WM_KEYDOWN if !held.ctrl => WM_SYSKEYDOWN,
                WM_KEYUP if !held.ctrl => WM_SYSKEYUP,
                _ => message,
            };
            (system, w, l | ALT_DOWN)
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_RBUTTONUP
        | WM_RBUTTONDBLCLK | WM_MBUTTONDOWN | WM_MBUTTONUP | WM_MBUTTONDBLCLK => {
            let shift = if held.shift { MK_SHIFT } else { 0 };
            let ctrl = if held.ctrl { MK_CONTROL } else { 0 };
            (message, w | shift | ctrl, l)
        }
        _ => (message, w, l),
    }
}

/// The key state `keys` with `held` down: the left key of each, and the code
/// that stands for both sides. Locks and every other key stay as they are.
pub(crate) fn down(mut keys: [u8; 256], held: Modifiers) -> [u8; 256] {
    let both: [(bool, [VIRTUAL_KEY; 2]); 3] = [
        (held.ctrl, [VK_CONTROL, VK_LCONTROL]),
        (held.shift, [VK_SHIFT, VK_LSHIFT]),
        (held.alt, [VK_MENU, VK_LMENU]),
    ];
    for key in both.iter().filter(|(held, _)| *held).flat_map(|(_, of)| of) {
        keys[usize::from(key.0)] |= 0x80;
    }
    keys
}

/// Whether an app has taken `posted` messages: `answers`, asked with the time
/// that is left of `wait`, says yes once for each and `ROUNDS` times more.
pub(crate) fn taken(
    posted: usize,
    mut answers: impl FnMut(Duration) -> bool,
    wait: Duration,
) -> bool {
    let began = Instant::now();
    (0..posted + ROUNDS).all(|round| {
        if round > 0 {
            sleep(REST);
        }
        let left = wait.saturating_sub(began.elapsed());
        !left.is_zero() && answers(left)
    })
}

/// Whether the app of `to` answers a message that asks for nothing within
/// `wait`.
fn answers(to: HWND, wait: Duration) -> bool {
    let millis = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX).max(1);
    // SAFETY: the message has no pointer in it, and none is given for its
    // answer; a handle that names no window makes the call fail.
    let sent = unsafe {
        let (none, flags) = ((WPARAM(0), LPARAM(0)), SMTO_ABORTIFHUNG);
        SendMessageTimeoutW(to, WM_NULL, none.0, none.1, flags, millis, None)
    };
    sent.0 != 0
}

/// The share of the input of an app's thread with this one, and the key state
/// they had in common when it began.
struct Share {
    me: u32,
    thread: u32,
    was: [u8; 256],
    ended: bool,
}

impl Share {
    fn begin(to: HWND) -> windows::core::Result<Self> {
        // SAFETY: the calls take their arguments by value; a handle that names
        // no window gives thread 0, which no thread shares input with.
        let (me, thread) = unsafe { (GetCurrentThreadId(), GetWindowThreadProcessId(to, None)) };
        // SAFETY: as above.
        unsafe { AttachThreadInput(me, thread, true) }.ok()?;
        let mut was = [0; 256];
        // SAFETY: `was` is the 256 bytes the first call writes. The other ends
        // the share of a state that could not be read.
        unsafe {
            if let Err(unread) = GetKeyboardState(&mut was) {
                _ = AttachThreadInput(me, thread, false);
                return Err(unread);
            }
        }
        Ok(Self {
            me,
            thread,
            was,
            ended: false,
        })
    }

    /// Puts the key state back and ends the share, once.
    fn end(&mut self) -> windows::core::Result<()> {
        if self.ended {
            return Ok(());
        }
        self.ended = true;
        // SAFETY: the state is the 256 bytes the first call reads, and the
        // second takes its arguments by value.
        unsafe {
            let back = SetKeyboardState(&self.was);
            // The share ends whatever became of that: what is set in it does
            // not outlive it.
            AttachThreadInput(self.me, self.thread, false).ok()?;
            back
        }
    }
}

impl Drop for Share {
    fn drop(&mut self) {
        _ = self.end();
    }
}

fn refused(why: &str) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!("{why}, so nothing was posted. Run the line again"),
    )
}

/// Posts `messages`, a press and its release, to the window `to` through
/// `post`, with `held` down for its app from before the first until the app
/// has taken the last. The caller has shown that the app takes no modifier as
/// held (`plain`).
pub(super) fn send_held(
    to: HWND,
    held: Modifiers,
    messages: &[Message],
    post: impl FnMut(Message) -> windows::core::Result<()>,
) -> Result<(), Error> {
    if !answers(to, ANSWERS) {
        return Err(refused(
            "the app does not answer now, and could take the press later without its modifier",
        ));
    }
    let failed = |failed| {
        refused(&format!(
            "Windows did not let a modifier be held for the app ({failed})"
        ))
    };
    let mut share = Share::begin(to).map_err(failed)?;
    if plain::held(&share.was) {
        return Err(refused("a modifier key went down just now"));
    }
    // SAFETY: the state is the 256 bytes the call reads.
    unsafe { SetKeyboardState(&down(share.was, held)) }.map_err(failed)?;
    let messages: Vec<Message> = messages.iter().map(|at| with(held, *at)).collect();
    let sent = send(&messages, post).and_then(|()| {
        if taken(messages.len(), |left| answers(to, left), WAIT) {
            return Ok(());
        }
        Err(Error::new(
            ErrorCode::Io,
            format!(
                "the press was posted, and the app has not come back from it in {} seconds: it \
                 is busy with it, or takes it later without the modifier. Observe before you \
                 send it again",
                WAIT.as_secs()
            ),
        ))
    });
    let ended = share.end().map_err(|failed| {
        Error::new(
            ErrorCode::Io,
            format!(
                "the press was posted, and Windows did not end the share of the app's keys that \
                 held the modifier: {failed}"
            ),
        )
    });
    sent.and(ended)
}
