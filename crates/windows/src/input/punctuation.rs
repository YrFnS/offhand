//! The key of a punctuation mark, which the keyboard layout of the window in
//! front decides: `/` has a key of its own in the United States and is
//! Shift with `7` in Germany.
//!
//! A key goes by one name, that of what it gives with nothing held, and a
//! letter or a digit by that letter or digit. A mark that needs Shift is
//! refused with the line that presses it, and Shift is not added here: the
//! safety gate and the person who lists a shortcut in `safety.risk_keys`
//! know a combination by the keys the line names, so the same keys must not
//! have a second name.

use std::cell::Cell;

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, MAPVK_VK_TO_CHAR, MapVirtualKeyExW, VIRTUAL_KEY, VkKeyScanExW,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// The bit of `VkKeyScanExW`'s answer that says Shift is held for the
/// character, in the byte that holds nothing but such bits.
const WITH_SHIFT: u8 = 1;

/// The bits of `MapVirtualKeyExW`'s answer that are a character. The top bit
/// says that the key gives an accent for the next letter.
const CHARACTER: u32 = 0x7FFF_FFFF;

thread_local! {
    /// The mark whose key was pressed last, and that key. The shortcut can
    /// bring a window with another layout to the front before the release.
    static LAST: Cell<Option<(char, VIRTUAL_KEY)>> = const { Cell::new(None) };
}

/// Whether `c` is a character that a key line names a key by and that is no
/// letter and no digit.
pub(super) fn is(c: char) -> bool {
    !c.is_alphanumeric() && !c.is_whitespace() && !c.is_control()
}

/// The key to press for `mark`, or to `release`, which is the one pressed
/// whatever the layout is by then.
pub(super) fn key(mark: char, release: bool) -> Result<VIRTUAL_KEY, Error> {
    if release
        && let Some((of, pressed)) = LAST.get()
        && of == mark
    {
        return Ok(pressed);
    }
    let found = now(mark)?;
    if !release {
        LAST.set(Some((mark, found)));
    }
    Ok(found)
}

/// The key of `mark` on the layout of the window in front.
fn now(mark: char) -> Result<VIRTUAL_KEY, Error> {
    // SAFETY: the calls take their arguments by value. With no window in
    // front the thread is 0, which stands for the calling one.
    let layout =
        unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) };
    let scan = |unit| {
        // SAFETY: the call takes a character and a layout by value.
        unsafe { VkKeyScanExW(unit, layout) }
    };
    let alone = |code| {
        // SAFETY: the call takes a key code, a kind and a layout by value.
        unsafe { MapVirtualKeyExW(code, MAPVK_VK_TO_CHAR, Some(layout)) }
    };
    on(mark, scan, alone)
}

/// The key of `mark` on a layout. `scan` is `VkKeyScanExW` there: the key and
/// what is held with it for a character, or -1. `alone` is what a key gives
/// with nothing held, as `MapVirtualKeyExW` answers.
pub(super) fn on(
    mark: char,
    scan: impl Fn(u16) -> i16,
    alone: impl Fn(u32) -> u32,
) -> Result<VIRTUAL_KEY, Error> {
    let refused = |why: String| {
        Error::new(
            ErrorCode::Unsupported,
            format!(
                "on the keyboard layout of the window in front {why}; a type line types any \
                 character"
            ),
        )
    };
    let none = || refused(format!("no key gives `{mark}`"));
    let unit = u16::try_from(u32::from(mark)).map_err(|_| none())?;
    let found = scan(unit);
    if found == -1 {
        return Err(none());
    }
    let [code, held] = found.to_le_bytes();
    // The keys of the letters and the digits have those as their codes.
    let name = if code.is_ascii_uppercase() || code.is_ascii_digit() {
        Some(char::from(code).to_ascii_lowercase())
    } else {
        char::from_u32(alone(code.into()) & CHARACTER).filter(|name| is(*name))
    };
    match (held, name) {
        (0, Some(name)) if name == mark => Ok(VIRTUAL_KEY(code.into())),
        (0, Some(name)) => Err(refused(format!(
            "`{mark}` is on the key of `{name}`, so name that key"
        ))),
        (WITH_SHIFT, Some(name)) => Err(refused(format!(
            "`{mark}` is Shift with another key, so write it with `shift+{name}`"
        ))),
        _ => Err(refused(format!("no key gives `{mark}` by itself"))),
    }
}
