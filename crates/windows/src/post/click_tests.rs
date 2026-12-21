//! Where a posted click goes: the key that opens an item of a menu bar,
//! the point a menu's window is sent, and that both stay inside the window
//! the platform admitted. Nothing here posts a message.

use std::ffi::c_void;

use offhand_core::error::ErrorCode;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{SC_KEYMENU, WM_SYSCOMMAND};

use super::click::{is_menu, key, opens, screen};
use super::{receiver, shows};

/// A handle with this number. No call is made with it.
fn window(number: usize) -> HWND {
    HWND(number as *mut c_void)
}

fn bar(labels: &[&str]) -> Vec<String> {
    labels.iter().map(|&label| label.to_owned()).collect()
}

#[test]
fn an_item_of_a_menu_bar_opens_with_the_key_its_menu_gives_it() {
    let classic = bar(&["&File", "&Edit", "&View", "&Help"]);
    assert_eq!(key(&classic, 3), Some(u16::from(b'h')));
    assert_eq!(key(&classic, 0), Some(u16::from(b'f')));
    // The key is the character after the mark, wherever it stands, and a
    // doubled mark is the character itself.
    let marked = bar(&["F&ormat", "Save && &Close", "Ünïcode"]);
    assert_eq!(key(&marked, 0), Some(u16::from(b'o')));
    assert_eq!(key(&marked, 1), Some(u16::from(b'c')));
    // With no mark it is the first character, in lower case.
    assert_eq!(key(&marked, 2), Some(0xFC));
}

#[test]
fn an_item_with_no_key_of_its_own_is_not_opened() {
    // Two items answer to one key: it would not open the one clicked.
    let shared = bar(&["&Help", "&History", "Hints", "&Edit"]);
    for item in 0..3 {
        assert_eq!(key(&shared, item), None, "{item}");
    }
    assert_eq!(key(&shared, 3), Some(u16::from(b'e')));
    // An item that is drawn has no text, and a point on no item names none.
    let drawn = bar(&["", "&Help"]);
    assert_eq!(key(&drawn, 0), None);
    assert_eq!(key(&drawn, 2), None);
    assert_eq!(key(&[], 0), None);
    // A key that is two UTF-16 units is not one the message can carry.
    assert_eq!(key(&bar(&["😀 Faces"]), 0), None);
}

#[test]
fn a_space_and_a_dash_open_no_item_of_the_bar() {
    // With a space the system command opens the window's own menu (move,
    // size, close), and with `-` that of a child window: other menus than
    // the item the gate judged.
    let odd = bar(&["& Space", "&-Dash", " Leading", "-", "&Help"]);
    for item in 0..4 {
        assert_eq!(key(&odd, item), None, "{item}");
    }
    assert_eq!(key(&odd, 4), Some(u16::from(b'h')));
}

#[test]
fn the_menu_opens_with_one_system_command_and_no_key() {
    let (message, command, letter) = opens(u16::from(b'h'));
    assert_eq!(message, WM_SYSCOMMAND);
    assert_eq!(command, SC_KEYMENU as usize);
    assert_eq!(letter, 0x68);
}

#[test]
fn a_menus_window_is_sent_the_point_as_the_screen_has_it() {
    assert_eq!(screen(POINT { x: 265, y: 137 }), (137 << 16) | 265);
    assert_eq!(screen(POINT { x: 0, y: 0 }), 0);
    // A point on a display left of or above the main one: each half is a
    // signed 16-bit number, as a mouse message carries it.
    let left = screen(POINT { x: -5, y: 20 });
    assert_eq!((left & 0xFFFF) as u16 as i16, -5);
    assert_eq!((left >> 16) as i16, 20);
    let above = screen(POINT { x: 7, y: -3 });
    assert_eq!((above & 0xFFFF) as u16 as i16, 7);
    assert_eq!((above >> 16) as i16, -3);
}

#[test]
fn a_handle_that_names_no_window_is_no_menu() {
    assert!(!is_menu(window(0)));
    assert!(!is_menu(HWND::default()));
}

/// The checks of `post` are made against the window the platform admitted.
/// For an element of a dialog that is the dialog, so what is posted for it
/// goes to the dialog or inside it, and not to the window behind it.
#[test]
fn a_post_for_an_owned_window_stays_in_that_window() {
    let (session, dialog, field, other) = (window(7), window(8), window(9), window(10));
    assert_eq!(shows(dialog, dialog, (5, 5)), Ok(()));
    for top in [session, other, window(0)] {
        let refused = shows(top, dialog, (5, 5)).expect_err("another window shows there");
        assert_eq!(refused.code, ErrorCode::Refused, "{top:?}");
    }
    // The field is a window inside the dialog: its root is the dialog.
    assert_eq!(receiver(field, dialog, dialog), Ok(field));
    for root in [session, other, window(0)] {
        let refused = receiver(field, root, dialog).expect_err("it is another window's");
        assert_eq!(refused.code, ErrorCode::Refused, "{root:?}");
    }
    // And a dialog's field takes nothing through the session's window.
    let refused = receiver(field, dialog, session).expect_err("the dialog is not the session's");
    assert_eq!(refused.code, ErrorCode::Refused);
}
