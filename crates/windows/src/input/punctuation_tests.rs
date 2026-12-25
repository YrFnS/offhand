//! What `VkKeyScanExW` and `MapVirtualKeyExW` answer is written down here
//! for a few keys of three layouts.

use offhand_core::actions::{Key, KeyCombo};
use offhand_core::error::ErrorCode;
use offhand_core::platform::InputKey;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, KEYEVENTF_KEYUP};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::punctuation::{is, on};
use super::stroke;

/// The keys of a layout: each code with what it gives alone and with Shift.
type Layout = &'static [(u8, char, char)];

const US: Layout = &[
    (0xBF, '/', '?'),
    (0xBB, '=', '+'),
    (0xDE, '\'', '"'),
    (0x37, '7', '&'),
    (0xC0, '`', '~'),
];
const GERMAN: Layout = &[(0x37, '7', '/'), (0xBB, '+', '*'), (0xBE, '.', ':')];
/// The digits need Shift there.
const FRENCH: Layout = &[(0x31, '&', '1'), (0xBE, ';', '.'), (0xBC, ',', '?')];

/// The code of the key of `mark`, or what the refusal says.
fn code(layout: Layout, mark: char) -> Result<u16, String> {
    let scan = |unit: u16| {
        let is = |c: char| u32::from(c) == u32::from(unit);
        let mut keys = layout.iter();
        let found = keys.find_map(|(code, alone, shifted)| {
            let held = is(*alone).then_some(0).or(is(*shifted).then_some(1))?;
            Some(i16::from_le_bytes([*code, held]))
        });
        found.unwrap_or(-1)
    };
    let alone = |code: u32| {
        let mut keys = layout.iter();
        let key = keys.find(|(of, ..)| u32::from(*of) == code);
        // `MapVirtualKeyExW` names a digit's key by the digit it types.
        key.map_or(0, |(_, alone, _)| u32::from(*alone))
    };
    on(mark, scan, alone).map(|key| key.0).map_err(|error| {
        assert_eq!(error.code, ErrorCode::Unsupported);
        error.message
    })
}

#[test]
fn a_mark_is_the_key_that_gives_it_with_nothing_held() {
    for (layout, mark, key) in [
        (US, '/', 0xBF),
        (US, '=', 0xBB),
        (US, '\'', 0xDE),
        (GERMAN, '+', 0xBB),
        (GERMAN, '.', 0xBE),
        (FRENCH, ';', 0xBE),
    ] {
        assert_eq!(code(layout, mark), Ok(key), "{mark}");
    }
}

/// The gate judges a combination by the keys the line names, so no key has
/// two names, and Shift is never held unsaid.
#[test]
fn a_mark_that_is_another_key_is_refused_with_the_name_of_that_key() {
    for (layout, mark, says) in [
        (US, '?', "`shift+/`"),
        (US, '+', "`shift+=`"),
        (US, '"', "`shift+'`"),
        (US, '&', "`shift+7`"),
        (GERMAN, '/', "`shift+7`"),
        (FRENCH, '.', "`shift+;`"),
        (FRENCH, '&', "the key of `1`"),
        (GERMAN, '~', "no key gives `~`"),
        (US, '€', "no key gives `€`"),
        (US, '😀', "no key gives"),
    ] {
        let refused = code(layout, mark).expect_err("it has no key of its own");
        assert!(refused.contains(says), "{mark}: {refused}");
    }
}

#[test]
fn a_mark_with_another_modifier_or_an_unnamed_key_is_refused() {
    // Ctrl with Alt, which is AltGr, and a key that gives nothing alone.
    for (held, alone) in [(6, '7'), (2, '/'), (0, '\0'), (1, '\0')] {
        let found = on('{', |_| i16::from_le_bytes([0xBF, held]), |_| alone.into());
        assert!(found.is_err(), "{held} {alone:?}");
    }
    // An accent for the next letter is a key as any other.
    let accent = on('^', |_| 0xDC, |_| 0x8000_0000 | u32::from('^'));
    assert_eq!(accent.map(|key| key.0), Ok(0xDC));
}

#[test]
fn a_letter_or_a_digit_is_no_punctuation() {
    for mark in ['/', '=', '`', '\'', '"', '§', '،'] {
        assert!(is(mark), "{mark}");
    }
    for other in ['a', '7', 'é', 'ش', '٣', ' ', '\n', '\0'] {
        assert!(!is(other), "{other:?}");
    }
}

/// Reads the layout of this computer, and asks more only of the one of the
/// United States.
#[test]
fn a_mark_is_released_by_the_key_it_was_pressed_by() {
    let KeyCombo { key, .. } = KeyCombo::parse("ctrl+/").expect("it is a combination");
    assert_eq!(key, Key::Char('/'));
    // SAFETY: the calls take their arguments by value.
    let layout =
        unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) };
    if layout.0 as usize & 0xFFFF_FFFF != 0x0409_0409 {
        println!("another layout: {layout:?}");
        return;
    }
    let pressed = stroke(InputKey::Key(key), false).expect("it has a key");
    let released = stroke(InputKey::Key(key), true).expect("it has a key");
    assert_eq!((pressed.wVk.0, pressed.dwFlags.0), (0xBF, 0));
    assert_eq!((released.wVk.0, released.dwFlags), (0xBF, KEYEVENTF_KEYUP));
    let shifted = KeyCombo::parse("ctrl++").expect("it is a combination").key;
    let refused = stroke(InputKey::Key(shifted), false).expect_err("it needs Shift");
    assert!(refused.message.contains("`shift+=`"), "{refused}");
}
