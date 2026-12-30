//! Text and keys for an element of a WinUI window: which window they are
//! posted to, each case in which none are, and that every character and
//! every key has a post of its own. Nothing here asks an app anything.

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::ErrorCode;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_ButtonControlTypeId, UIA_ComboBoxControlTypeId, UIA_EditControlTypeId,
    UIA_WindowControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{WM_CHAR, WM_KEYDOWN, WM_KEYUP};

use super::keys::{pressed, typed};
use super::winui::{SITE, taken_by};
use super::wpf::in_turn;

fn window(number: usize) -> HWND {
    HWND(number as *mut _)
}

/// The windows inside one of a WinUI 3 app, as a run listed them.
fn inside() -> Vec<(HWND, String)> {
    let classes = [
        "InputNonClientPointerSource",
        "Microsoft.UI.Content.DesktopChildSiteBridge",
        SITE,
    ];
    let numbered = classes.iter().enumerate();
    numbered
        .map(|(at, class)| (window(at + 1), (*class).to_owned()))
        .collect()
}

const FIELD: [windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID; 2] =
    [UIA_EditControlTypeId, UIA_WindowControlTypeId];

#[test]
fn the_keys_of_a_field_and_of_a_button_go_to_the_one_window_that_takes_them() {
    assert_eq!(taken_by(&FIELD, true, &inside()), Ok(window(3)));
    let button = [UIA_ButtonControlTypeId, UIA_WindowControlTypeId];
    assert_eq!(taken_by(&button, true, &inside()), Ok(window(3)));
}

#[test]
fn an_element_that_another_window_draws_gets_no_keys() {
    let refused = taken_by(&FIELD, false, &inside()).expect_err("its keys would go elsewhere");
    assert_eq!(refused.code, ErrorCode::Refused);
    assert!(refused.message.contains("Nothing was posted"), "{refused}");
}

#[test]
fn no_keys_where_not_one_window_of_winui_takes_them() {
    let mut two = inside();
    two.push((window(4), SITE.to_owned()));
    let mut with_another = inside();
    with_another.push((window(4), "Another.InputSite.WindowClass".to_owned()));
    let only_another = vec![(window(1), "Another.InputSite.WindowClass".to_owned())];
    let none = vec![(window(1), "SomeOtherClass".to_owned())];
    for inside in [two, with_another, only_another, none, Vec::new()] {
        let left = taken_by(&FIELD, true, &inside).expect_err("nothing says where a key goes");
        assert_eq!(left.code, ErrorCode::Unsupported, "{inside:?}");
        assert!(left.message.contains("Nothing was posted"), "{left}");
    }
}

#[test]
fn the_field_of_a_combo_box_gets_no_keys() {
    let field = [
        UIA_EditControlTypeId,
        UIA_ComboBoxControlTypeId,
        UIA_WindowControlTypeId,
    ];
    let left = taken_by(&field, true, &inside()).expect_err("what text chooses was not run");
    assert_eq!(left.code, ErrorCode::Unsupported);
    assert!(left.message.contains("`set #N \"text\"`"), "{left}");
}

#[test]
fn each_character_and_each_key_is_posted_alone_and_enter_is_one_of_them() {
    let mut messages = typed("ab\n").expect("it is text");
    messages.extend(pressed(Key::Named(NamedKey::Tab)).expect("it has a code"));
    let mut posted = Vec::new();
    let ran = in_turn(&messages, |part| {
        posted.push(part.iter().map(|one| one.0).collect::<Vec<u32>>());
        Ok(())
    });
    let key = vec![WM_KEYDOWN, WM_KEYUP];
    assert_eq!(ran, Ok(()));
    assert_eq!(posted, [vec![WM_CHAR], vec![WM_CHAR], key.clone(), key]);
}
