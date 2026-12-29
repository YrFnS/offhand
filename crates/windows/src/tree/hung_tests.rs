//! Tests for `hung`: the words of its two errors, that no window is not a
//! hung one, and what a read keeps of a window that is not hung. No window
//! is made.

use std::time::Duration;

use offhand_core::perception::Role;
use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::Foundation::{E_FAIL, ERROR_APP_HANG, HWND};
use windows::core::{Error, HRESULT};

use super::held_tests::one_reader;
use super::hung::{awake, awake_inside, leave_out, said};
use super::{Kept, TreeReader};
use crate::com::ComApartment;
use crate::window_list;

#[test]
fn a_hung_window_and_one_inside_have_words_of_their_own() {
    let hung = ERROR_APP_HANG.to_hresult();
    let told = |code: HRESULT| said(&Error::from(code)).map(|said| said.message);
    let (window, inside) = (told(hung), told(HRESULT(hung.0 | 0x2000_0000)));
    let (window, inside) = (window.expect("a hung window"), inside.expect("one inside"));
    assert!(window.starts_with("the window is not answering Windows"));
    assert!(inside.starts_with("a window inside the window is not answering Windows"));
    for said in [window, inside] {
        assert!(
            said.ends_with(
                "calls it hung; nothing was asked of its app and nothing was sent to it"
            )
        );
    }
    // Any other failure is not one of a hung window.
    assert_eq!(told(E_FAIL), None);
}

#[test]
fn no_window_is_not_a_hung_one() {
    let none = HWND::default();
    assert!(awake(none).is_ok() && awake_inside(none).is_ok());
}

#[test]
fn a_window_that_is_not_hung_stays_in_a_read_and_a_stand_in_for_it_names_nothing() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let mut reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    // Two handles that name no window, so Windows calls neither hung.
    let (top, inner) = (HWND(-2_isize as *mut _), HWND(-4_isize as *mut _));
    assert!(!window_list::exists(top) && !window_list::exists(inner));
    // Any live element will do: nothing is asked of it. This is the desktop's.
    let kept = |window, stands_in| Kept {
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        element: unsafe { reader.automation.GetRootElement() }.expect("the desktop is one"),
        password: false,
        window,
        stands_in,
    };
    let mut live = vec![kept(top, false), kept(inner, false), kept(inner, true)];
    let new = |handle, role, name: &str| RawElement::new(ElementHandle(handle), role, name);
    let mut root = new(7, Role::Window, "top");
    let mut part = new(8, Role::Group, "inner");
    part.children.push(new(9, Role::Button, "in it"));
    root.children.push(part);
    let read = root.clone();
    leave_out(top, &mut root, 7, &mut live);
    assert_eq!((root, live.len()), (read, 3));
    // The last was kept in place of a hung window, which is none by now.
    reader.handles.keep(top, 7, live);
    assert!(reader.live(ElementHandle(8)).is_some());
    assert!(reader.live(ElementHandle(9)).is_none());
    assert!(reader.refresh_in_time(ElementHandle(9)).is_none());
    assert!(reader.element(ElementHandle(9)).is_none());
    assert_eq!(reader.awake(ElementHandle(9)), Ok(()));
}
