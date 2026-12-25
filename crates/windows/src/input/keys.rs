//! The virtual-key code of each key of a `key` line.

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{InputKey, Modifier};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL,
    VK_LWIN, VK_MENU, VK_SHIFT,
};

use super::punctuation;
use crate::watch::virtual_key;

/// A press or a release of one key, by its virtual-key code. A
/// punctuation mark is the key that gives it on the keyboard layout of the
/// window in front (`punctuation`). `unsupported` for any other character
/// but a letter from a to z and a digit. A `Text` types any character.
// shortcut: no scan code is sent, so a program that reads scan codes and
// not key codes (some games, a remote desktop) sees no key; fill `wScan`
// from `MapVirtualKeyW` when one is met.
pub(crate) fn stroke(key: InputKey, release: bool) -> Result<KEYBDINPUT, Error> {
    let (code, extended) = match key {
        InputKey::Modifier(Modifier::Ctrl) => (VK_CONTROL, false),
        InputKey::Modifier(Modifier::Shift) => (VK_SHIFT, false),
        InputKey::Modifier(Modifier::Alt) => (VK_MENU, false),
        InputKey::Modifier(Modifier::Meta) => (VK_LWIN, true),
        InputKey::Key(Key::Char(mark)) if punctuation::is(mark) => {
            (punctuation::key(mark, release)?, false)
        }
        InputKey::Key(key) => code(key)?,
    };
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if release {
        flags |= KEYEVENTF_KEYUP;
    }
    Ok(KEYBDINPUT {
        wVk: code,
        dwFlags: flags,
        ..Default::default()
    })
}

/// The virtual-key code of `key`, and whether Windows calls the key
/// extended. `unsupported` for a key with no code of its own, as for a
/// character whose key depends on the keyboard layout.
pub(crate) fn code(key: Key) -> Result<(VIRTUAL_KEY, bool), Error> {
    let code = virtual_key(key).and_then(|code| u16::try_from(code).ok());
    let code = code.ok_or_else(|| {
        Error::new(
            ErrorCode::Unsupported,
            format!(
                "`{key}` is not a key that every keyboard layout has, as the named keys, the \
                 letters from a to z and the digits are; a type line types any character"
            ),
        )
    })?;
    Ok((VIRTUAL_KEY(code), is_extended(key)))
}

/// True for a key Windows calls extended: the keys between the letters and
/// the number pad, which share their codes with keys of the number pad.
/// Without the mark Windows takes the press for the number pad's key.
const fn is_extended(key: Key) -> bool {
    match key {
        Key::Named(
            NamedKey::Delete
            | NamedKey::Insert
            | NamedKey::Home
            | NamedKey::End
            | NamedKey::PageUp
            | NamedKey::PageDown
            | NamedKey::Up
            | NamedKey::Down
            | NamedKey::Left
            | NamedKey::Right,
        ) => true,
        Key::Char(_)
        | Key::Named(
            NamedKey::Enter
            | NamedKey::Tab
            | NamedKey::Escape
            | NamedKey::Space
            | NamedKey::Backspace
            | NamedKey::F(_),
        ) => false,
    }
}
