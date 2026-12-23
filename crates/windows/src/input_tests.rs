//! The events drive mode posts, as they are laid out: no test here posts
//! one. The flag and key-code numbers are the ones in Microsoft's
//! documentation of `MOUSEINPUT`, `KEYBDINPUT` and the virtual-key codes.

use std::cell::Cell;
use std::time::{Duration, Instant};

use offhand_core::actions::{Button, Direction, Key, NamedKey};
use offhand_core::error::ErrorCode;
use offhand_core::platform::{InputKey, Modifier};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    KEYBD_EVENT_FLAGS, KEYBDINPUT, MOUSE_EVENT_FLAGS, VIRTUAL_KEY,
};

use crate::input::{
    Desktop, all_taken, notch, paced, pointer, pressed, scaled, stroke, turn_each, typed,
};

const EXTENDED: u32 = 0x1;
const RELEASE: u32 = 0x2;
const UNICODE: u32 = 0x4;

/// A keyboard event as `KEYBDINPUT` holds it.
fn key(code: u16, unit: u16, flags: u32) -> KEYBDINPUT {
    KEYBDINPUT {
        wVk: VIRTUAL_KEY(code),
        wScan: unit,
        dwFlags: KEYBD_EVENT_FLAGS(flags),
        time: 0,
        dwExtraInfo: 0,
    }
}

/// The press and the release that type one UTF-16 unit.
fn unit(unit: u16) -> [KEYBDINPUT; 2] {
    [key(0, unit, UNICODE), key(0, unit, UNICODE | RELEASE)]
}

fn enter() -> Vec<KEYBDINPUT> {
    vec![key(0x0D, 0, 0), key(0x0D, 0, RELEASE)]
}

/// A notch over a closed list is a choice that nobody judged, and the notch
/// before can have moved the list under the pointer.
#[test]
fn the_wheel_stops_where_a_notch_would_choose_from_a_closed_list() {
    for (list_after, wanted) in [(0, 0), (2, 2), (9, 3)] {
        let sent = Cell::new(0);
        let send = || {
            sent.set(sent.get() + 1);
            Ok(())
        };
        let turned = turn_each(3, || Ok(sent.get() == list_after), send);
        assert_eq!(sent.get(), wanted);
        let code = turned.map_err(|error| error.code);
        let refused = Err(ErrorCode::Refused);
        assert_eq!(code, if wanted == 3 { Ok(()) } else { refused });
    }
    // A wheel of no notches asks nothing.
    let asked = || panic!("nothing is turned");
    assert_eq!(turn_each(0, asked, || Ok(())), Ok(()));
}

#[test]
fn a_pixel_is_sent_as_the_number_windows_turns_back_into_it() {
    // Display widths and heights, alone and side by side.
    for size in [1, 2, 3, 768, 1080, 1366, 1920, 2560, 3440, 3840, 5760, 7680] {
        for start in [0, -size, 1920] {
            for offset in 0..size {
                let number = scaled(start + offset, start, size).expect("the pixel is there");
                assert!(
                    (0..=65535).contains(&number),
                    "{number} for {offset} of {size}"
                );
                let back = i64::from(number) * i64::from(size) / 65536;
                assert_eq!(back, i64::from(offset), "{number} of {size}");
            }
            assert_eq!(scaled(start - 1, start, size), None);
            assert_eq!(scaled(start + size, start, size), None);
        }
    }
    assert_eq!(scaled(i32::MIN, i32::MAX, 1920), None, "no overflow");
    assert_eq!(scaled(5, 0, 0), None, "no display, no pixel");
}

#[test]
fn the_pointer_moves_to_a_place_on_the_whole_desktop() {
    // A second display to the left of the main one, which begins at 0.
    let desktop = Desktop {
        x: -1920,
        y: 0,
        width: 3840,
        height: 1080,
    };
    let corner = pointer(-1920, 0, desktop).unwrap();
    assert_eq!((corner.dx, corner.dy, corner.mouseData), (0, 0, 0));
    // Move, absolute, across the virtual desktop.
    assert_eq!(corner.dwFlags, MOUSE_EVENT_FLAGS(0x0001 | 0x8000 | 0x4000));

    let middle = pointer(0, 540, desktop).unwrap();
    assert_eq!((middle.dx, middle.dy), (32768, 32768));
    let last = pointer(1919, 1079, desktop).unwrap();
    assert_eq!(i64::from(last.dx) * 3840 / 65536, 3839);
    assert_eq!(i64::from(last.dy) * 1080 / 65536, 1079);

    for (x, y) in [(-1921, 0), (1920, 0), (0, -1), (0, 1080)] {
        let error = pointer(x, y, desktop).expect_err("no display holds the point");
        assert_eq!(error.code, ErrorCode::Refused, "{error}");
        assert!(error.message.contains(&format!("({x}, {y})")), "{error}");
    }
}

#[test]
fn each_button_has_its_press_and_its_release() {
    for (button, down, up) in [
        (Button::Left, 0x0002, 0x0004),
        (Button::Right, 0x0008, 0x0010),
        (Button::Middle, 0x0020, 0x0040),
    ] {
        for (press, flags) in [(true, down), (false, up)] {
            let event = pressed(button, press, false);
            assert_eq!(event.dwFlags, MOUSE_EVENT_FLAGS(flags), "{button:?}");
            // A button event says nothing of where the pointer is.
            assert_eq!((event.dx, event.dy, event.mouseData), (0, 0, 0));
        }
    }
}

#[test]
fn swapped_buttons_post_the_other_of_left_and_right() {
    for press in [true, false] {
        let plain = |button| pressed(button, press, false);
        let swapped = |button| pressed(button, press, true);
        assert_eq!(swapped(Button::Left), plain(Button::Right));
        assert_eq!(swapped(Button::Right), plain(Button::Left));
        assert_eq!(swapped(Button::Middle), plain(Button::Middle));
    }
}

#[test]
fn a_notch_turns_the_wheel_one_way() {
    for (direction, flags, distance) in [
        (Direction::Up, 0x0800, 120),
        (Direction::Down, 0x0800, -120),
        (Direction::Right, 0x1000, 120),
        (Direction::Left, 0x1000, -120),
    ] {
        let event = notch(direction);
        assert_eq!(event.dwFlags, MOUSE_EVENT_FLAGS(flags), "{direction:?}");
        assert_eq!(event.mouseData.cast_signed(), distance, "{direction:?}");
        assert_eq!((event.dx, event.dy), (0, 0));
    }
}

#[test]
fn a_key_is_pressed_and_released_by_its_code() {
    let named = |named| InputKey::Key(Key::Named(named));
    let letter = |letter| InputKey::Key(Key::Char(letter));
    for (pressed, code, extended) in [
        (InputKey::Modifier(Modifier::Ctrl), 0x11, 0),
        (InputKey::Modifier(Modifier::Shift), 0x10, 0),
        (InputKey::Modifier(Modifier::Alt), 0x12, 0),
        (InputKey::Modifier(Modifier::Meta), 0x5B, EXTENDED),
        (letter('c'), 0x43, 0),
        (letter('7'), 0x37, 0),
        (named(NamedKey::Enter), 0x0D, 0),
        (named(NamedKey::Tab), 0x09, 0),
        (named(NamedKey::Escape), 0x1B, 0),
        (named(NamedKey::Space), 0x20, 0),
        (named(NamedKey::Backspace), 0x08, 0),
        (named(NamedKey::F(5)), 0x74, 0),
        (named(NamedKey::Delete), 0x2E, EXTENDED),
        (named(NamedKey::Insert), 0x2D, EXTENDED),
        (named(NamedKey::Home), 0x24, EXTENDED),
        (named(NamedKey::End), 0x23, EXTENDED),
        (named(NamedKey::PageUp), 0x21, EXTENDED),
        (named(NamedKey::PageDown), 0x22, EXTENDED),
        (named(NamedKey::Up), 0x26, EXTENDED),
        (named(NamedKey::Down), 0x28, EXTENDED),
        (named(NamedKey::Left), 0x25, EXTENDED),
        (named(NamedKey::Right), 0x27, EXTENDED),
    ] {
        assert_eq!(stroke(pressed, false), Ok(key(code, 0, extended)));
        assert_eq!(stroke(pressed, true), Ok(key(code, 0, extended | RELEASE)));
    }
}

#[test]
fn a_character_whose_key_depends_on_the_layout_is_not_a_key() {
    for character in ['/', '=', 'é', 'ش'] {
        for release in [false, true] {
            let error = stroke(InputKey::Key(Key::Char(character)), release)
                .expect_err("no key code is this character's on every layout");
            assert_eq!(error.code, ErrorCode::Unsupported, "{error}");
            assert!(error.message.contains(character), "{error}");
        }
    }
}

#[test]
fn text_is_typed_as_characters_and_not_as_keys() {
    let groups = typed("aé ش\t").unwrap();
    let units = [0x61, 0xE9, 0x20, 0x0634, 0x09].map(|code| unit(code).to_vec());
    assert_eq!(groups, units);
    assert_eq!(typed(""), Ok(Vec::new()));
}

#[test]
fn a_character_outside_the_first_plane_is_typed_as_its_two_halves() {
    // U+1F600 is the pair D83D DE00.
    let halves = [unit(0xD83D), unit(0xDE00)].concat();
    assert_eq!(typed("😀"), Ok(vec![halves]));
    assert_eq!(
        typed("😀a").unwrap().len(),
        2,
        "one group for each character"
    );
}

#[test]
fn a_line_break_is_one_press_of_enter_however_it_is_spelled() {
    let a = || unit(0x61).to_vec();
    let groups = typed("a\r\na\na\ra").unwrap();
    assert_eq!(groups, [a(), enter(), a(), enter(), a(), enter(), a()]);
    assert_eq!(typed("\n\n"), Ok(vec![enter(), enter()]));
}

#[test]
fn a_control_character_stops_the_text_before_any_of_it_is_typed() {
    // Ctrl+V, Escape, backspace, delete and a C1 control.
    for control in ['\u{16}', '\u{1b}', '\u{8}', '\u{7f}', '\u{85}', '\0'] {
        let error = typed(&format!("ab{control}")).expect_err("a control is no text");
        assert_eq!(error.code, ErrorCode::Unsupported, "{error}");
        let escape = format!("\\u{{{:x}}}", u32::from(control));
        assert!(error.message.contains(&escape), "{error}");
    }
}

#[test]
fn a_wait_follows_every_character_the_last_one_too() {
    // Core sends a text one character to an event, so one character waits.
    for (text, pause) in [("a", 30), ("abc", 20), ("😀\n", 20)] {
        let characters = typed(text).unwrap();
        let mut sent = Vec::new();
        let started = Instant::now();
        let done = paced(&characters, Duration::from_millis(pause), |strokes| {
            sent.push(strokes.to_vec());
            Ok(())
        });
        let waits = u32::try_from(characters.len()).unwrap();
        assert!(
            started.elapsed() >= Duration::from_millis(pause) * waits,
            "{text:?}"
        );
        assert_eq!(
            (done, sent),
            (Ok(()), characters),
            "each character once, in order"
        );
    }
}

#[test]
fn a_character_that_is_not_taken_ends_the_text() {
    let mut sent = 0;
    let blocked = paced(&typed("abc").unwrap(), Duration::ZERO, |_| {
        sent += 1;
        all_taken(sent % 2, 1)
    });
    assert_eq!(blocked.unwrap_err().code, ErrorCode::PermissionMissing);
    assert_eq!(sent, 2, "nothing is typed after the character that failed");
}

#[test]
fn fewer_events_taken_than_posted_is_an_error() {
    assert_eq!(all_taken(2, 2), Ok(()));
    assert_eq!(all_taken(0, 0), Ok(()));
    for (taken, posted) in [(0, 1), (1, 2), (3, 4), (2, 1)] {
        let error = all_taken(taken, posted).expect_err("input was blocked");
        assert_eq!(error.code, ErrorCode::PermissionMissing, "{error}");
        let counts = format!("took {taken} of the {posted} input events");
        assert!(error.message.contains(&counts), "{error}");
    }
}
