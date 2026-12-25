//! The messages of typed text and of a key.

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_VSC, MapVirtualKeyW};
use windows::Win32::UI::WindowsAndMessaging::{WM_CHAR, WM_KEYDOWN, WM_KEYUP};

use super::{Message, error};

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
