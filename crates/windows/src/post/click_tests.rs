//! Where a posted click goes: the key that opens an item of a menu bar,
//! the point a menu's window is sent, which messages each kind of click and
//! the wheel become, and that all stay inside the window the platform
//! admitted. Nothing here posts a message. Of the two windows made here one
//! is never shown, and the other has no size and does not come to the front.

use std::ffi::c_void;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use offhand_core::actions::{Button, Direction};
use offhand_core::error::ErrorCode;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetClassNameW, IsWindowVisible, SC_KEYMENU, SW_SHOWNOACTIVATE,
    ShowWindow, WINDOW_EX_STYLE, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDBLCLK,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_SYSCOMMAND, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

use super::click::{
    clicked, clicked_again, is_menu, is_wpf, key, opens, screen, shows, shows_a_menu, turned, turns,
};
use super::receiver;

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
fn a_handle_that_names_no_window_is_no_menu_and_not_of_wpf() {
    for none in [window(0), HWND::default()] {
        assert!(!is_menu(none) && !is_wpf(none));
    }
}

#[test]
fn a_window_whose_app_does_not_answer_is_told_from_a_menu_all_the_same() {
    let (says, said) = mpsc::channel();
    let (ends, waits) = mpsc::channel::<()>();
    // The app: it makes a window, never shown, and then takes no message.
    let app = thread::spawn(move || {
        // SAFETY: the class is one Windows registers for every process, the
        // title is a static string, and no pointer outlives the call.
        let made = unsafe {
            let (plain, none) = (WINDOW_EX_STYLE(0), None);
            let (class, name) = (w!("STATIC"), w!("offhand test"));
            CreateWindowExW(
                plain, class, name, WS_POPUP, 0, 0, 10, 10, none, None, None, None,
            )
        };
        let made = made.expect("Windows makes a window that is not shown");
        says.send(made.0 as usize).expect("the test listens");
        _ = waits.recv();
        // SAFETY: a window this thread made, destroyed once.
        unsafe { DestroyWindow(made) }.expect("the window is this thread's");
    });
    let made = said.recv().expect("the window is made");
    let (tells, told) = mpsc::channel();
    thread::spawn(move || tells.send(is_menu(window(made))));
    let answer = told.recv_timeout(Duration::from_secs(2));
    // Whatever came of it the window goes, and a question that waits for
    // its thread is answered then.
    drop(ends);
    app.join().expect("the window was made and closed");
    assert_eq!(answer, Ok(false), "the question waited for the app");
}

#[test]
fn a_shown_window_of_a_menus_class_is_none_while_its_thread_has_no_menu_open() {
    // SAFETY: the class is one Windows registers for every process, the
    // title is a static string, and the room for the class outlives its call.
    let (class, shows, told) = unsafe {
        let (quiet, none) = (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, None);
        let (class, name) = (w!("STATIC"), w!("offhand test"));
        let made = CreateWindowExW(
            quiet, class, name, WS_POPUP, 0, 0, 0, 0, none, None, None, None,
        )
        .expect("Windows makes a window");
        _ = ShowWindow(made, SW_SHOWNOACTIVATE);
        let mut class = [0; 16];
        let read = GetClassNameW(made, &mut class);
        let class = String::from_utf16_lossy(&class[..read as usize]);
        let answers = (IsWindowVisible(made).as_bool(), shows_a_menu(made, &class));
        DestroyWindow(made).expect("the window is this thread's");
        (class, answers.0, answers.1)
    };
    // Its class is the one asked for and it shows: only the thread says no.
    assert!(shows, "the window shows");
    assert!(
        !told,
        "a window of the class {class:?} was told as a menu's"
    );
}

#[test]
fn a_click_is_its_button_down_and_held_then_up_at_one_place() {
    let at = (20 << 16) | 10;
    // Down says in its parameter which button is held: 1, 2 and 16.
    for (button, down, held, up) in [
        (Button::Left, WM_LBUTTONDOWN, 0x01, WM_LBUTTONUP),
        (Button::Right, WM_RBUTTONDOWN, 0x02, WM_RBUTTONUP),
        (Button::Middle, WM_MBUTTONDOWN, 0x10, WM_MBUTTONUP),
    ] {
        let wanted = [(down, held, at), (up, 0, at)];
        assert_eq!(clicked(at, button), wanted, "{button:?}");
    }
}

#[test]
fn the_second_press_of_a_double_click_is_named_where_a_window_asks_for_it() {
    let at = (20 << 16) | 10;
    for (button, twice, held, up) in [
        (Button::Left, WM_LBUTTONDBLCLK, 0x01, WM_LBUTTONUP),
        (Button::Right, WM_RBUTTONDBLCLK, 0x02, WM_RBUTTONUP),
        (Button::Middle, WM_MBUTTONDBLCLK, 0x10, WM_MBUTTONUP),
    ] {
        let wanted = [(twice, held, at), (up, 0, at)];
        assert_eq!(clicked_again(at, button), wanted, "{button:?}");
    }
}

#[test]
fn a_notch_of_the_wheel_is_120_away_from_the_hand_and_to_the_right() {
    let at = screen(POINT { x: -5, y: 20 });
    for (direction, message, by) in [
        (Direction::Up, WM_MOUSEWHEEL, 120),
        (Direction::Down, WM_MOUSEWHEEL, -120),
        (Direction::Right, WM_MOUSEHWHEEL, 120),
        (Direction::Left, WM_MOUSEHWHEEL, -120),
    ] {
        let (told, turned, place) = turned(direction, at);
        assert_eq!((told, place), (message, at), "{direction:?}");
        // The upper half is the signed distance, the lower the keys held.
        assert_eq!((turned >> 16) as u16 as i16, by, "{direction:?}");
        assert_eq!(turned & 0xFFFF, 0, "{direction:?}");
    }
}

#[test]
fn the_wheel_is_not_posted_where_it_would_choose_or_nothing_says_whether() {
    assert_eq!(turns(Ok(false)), Ok(()));
    let refused = turns(Ok(true)).expect_err("a notch chooses");
    assert_eq!(refused.code, ErrorCode::Refused);
    assert!(refused.message.contains("`set #N"), "{refused}");
    let gone = windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL);
    assert!(turns(Err(gone)).is_err());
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
