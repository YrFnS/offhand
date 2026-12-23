//! What an open menu does to a window: what the flags of a thread come
//! to, what Windows says of a window this test makes, which is never
//! shown and has no menu, and which element of a menu offers the collapse
//! that closes it. No menu is opened and no message is posted.

use std::ffi::c_void;

use offhand_core::perception::Role;
use offhand_core::platform::{ElementHandle, Menu, RawElement};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
};
use windows::core::w;

use super::menu::{closable, thread_of, told};
use crate::post::is_menu;

/// `GUI_CARETBLINKING` and `GUI_INMOVESIZE`: a thread with a caret, and
/// one whose window is being moved.
const NO_MENU: u32 = 0x1 | 0x2;

#[test]
fn a_thread_in_a_menus_loop_takes_what_its_other_windows_are_sent() {
    // `GUI_INMENUMODE`, `GUI_SYSTEMMENUMODE` and `GUI_POPUPMENUMODE`.
    for in_a_menu in [0x4, 0x8, 0x10, 0x4 | 0x10, 0x4 | NO_MENU] {
        assert_eq!(told(false, in_a_menu), Menu::Over, "{in_a_menu:#x}");
        // The menu's own window is the one that may be clicked.
        assert_eq!(told(true, in_a_menu), Menu::Itself, "{in_a_menu:#x}");
    }
    for none in [0, NO_MENU] {
        assert_eq!(told(false, none), Menu::Closed, "{none:#x}");
    }
}

#[test]
fn windows_says_that_a_thread_with_no_menu_open_is_in_none() {
    // SAFETY: the class is one Windows registers for every process, the
    // title is a static string, and no pointer outlives the call.
    let made = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("offhand test"),
            WS_POPUP,
            0,
            0,
            10,
            10,
            None,
            None,
            None,
            None,
        )
    };
    let window = made.expect("Windows makes a window that is not shown");
    let read = thread_of(window).expect("Windows says how this thread is");
    assert_eq!(told(is_menu(window), read.flags.0), Menu::Closed);
    // SAFETY: a window this thread made, destroyed once.
    unsafe { DestroyWindow(window) }.expect("the window is this thread's");
    // Of a handle that names no window Windows says nothing, which is no
    // answer that no menu is open.
    assert!(thread_of(window).is_none());
    assert!(thread_of(HWND(std::ptr::null_mut::<c_void>())).is_none());
}

#[test]
fn only_the_root_of_a_menu_offers_the_collapse_that_closes_it() {
    let mut item = RawElement::new(ElementHandle(2), Role::MenuItem, "About");
    let mut root = RawElement::new(ElementHandle(1), Role::Menu, "App");
    root.children = vec![item.clone()];
    closable(&mut root);
    assert!(root.capabilities.expand);
    assert_eq!(root.state.expanded, Some(true));
    assert!(!root.children[0].capabilities.expand);
    // An item read on its own is no root.
    closable(&mut item);
    assert!(!item.capabilities.expand);
    assert_eq!(item.state.expanded, None);
}
