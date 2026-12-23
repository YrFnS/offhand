//! A modifier key that is down and that offhand did not press.
//!
//! `SendInput` leaves the keys that are down as they are, and Microsoft's
//! documentation of it says to look at them with `GetAsyncKeyState` first.
//! A Ctrl the person holds makes a typed letter a shortcut, and their Shift
//! makes `delete` the `shift+delete` that the gate always asks about. The
//! watch on the person's input (`person`) sees such a key only when it goes
//! down or repeats while the watch runs, and core counts neither in the
//! grace time of a first batch. A key held since before is not seen.
//!
//! So the modifiers are looked at before each character and each press of a
//! key, and while one is down that is not offhand's own the event is
//! `refused`, as Linux does with a typed character. It does not wait for
//! the key to come up: core has checked the window in front by then, and
//! the person who lets go of Alt may have brought another one there.

use std::sync::atomic::{AtomicU8, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{InputEvent, InputKey, Modifier};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};

/// Each modifier with the code of its key. The first three codes stand for
/// the key on either side.
const KEYS: [(Modifier, VIRTUAL_KEY); 5] = [
    (Modifier::Ctrl, VK_CONTROL),
    (Modifier::Shift, VK_SHIFT),
    (Modifier::Alt, VK_MENU),
    (Modifier::Meta, VK_LWIN),
    (Modifier::Meta, VK_RWIN),
];

/// How long a modifier offhand let go of may still read as down: Windows
/// changes the state only after the hooks of `person` saw the release.
const UP_WITHIN: Duration = Duration::from_millis(50);

/// The modifiers offhand itself holds down, one bit for each (`bit`).
static OURS: AtomicU8 = AtomicU8::new(0);

const fn bit(modifier: Modifier) -> u8 {
    1 << modifier as u8
}

/// Whether Windows says that `key` is down right now.
fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: the call takes a key code by value and no pointer.
    unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 }
}

/// Posts `event` through `post`, unless it would arrive as a combination
/// with a modifier that somebody else holds.
pub(crate) fn posting(
    event: &InputEvent,
    post: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    guarded(event, &OURS, is_down, post)
}

/// `posting`, with the modifiers that are offhand's `ours` and what says
/// that a key is `down`. A release and the mouse are always let through.
pub(crate) fn guarded(
    event: &InputEvent,
    ours: &AtomicU8,
    down: impl Fn(VIRTUAL_KEY) -> bool,
    post: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    if matches!(event, InputEvent::Text(_) | InputEvent::KeyDown(_)) {
        let own = ours.load(Ordering::Relaxed);
        let mut others = KEYS.iter().filter(|(of, _)| own & bit(*of) == 0);
        if others.any(|(_, key)| down(*key)) {
            return Err(Error::new(
                ErrorCode::Refused,
                "a modifier key (Ctrl, Shift, Alt or the Windows key) is down that offhand did \
                 not press, as when the person holds one, and it makes a typed character or a \
                 key another command, so this one and the rest of the line were not posted; \
                 observe again, and run the rest once the key is up",
            ));
        }
    }
    if let InputEvent::KeyDown(InputKey::Modifier(pressed)) = event {
        ours.fetch_or(bit(*pressed), Ordering::Relaxed);
    }
    let posted = post();
    if let InputEvent::KeyUp(InputKey::Modifier(released)) = event {
        ours.fetch_and(!bit(*released), Ordering::Relaxed);
        let until = Instant::now() + UP_WITHIN;
        let still = || KEYS.iter().any(|(of, key)| of == released && down(*key));
        while still() && Instant::now() < until {
            sleep(Duration::from_millis(1));
        }
    }
    posted
}
