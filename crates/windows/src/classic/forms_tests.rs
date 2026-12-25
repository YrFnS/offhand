use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_ButtonControlTypeId, UIA_ComboBoxControlTypeId, UIA_DataGridControlTypeId,
    UIA_DataItemControlTypeId, UIA_MenuBarControlTypeId, UIA_MenuControlTypeId,
    UIA_MenuItemControlTypeId, UIA_PaneControlTypeId, UIA_StatusBarControlTypeId,
    UIA_TableControlTypeId, UIA_ToolBarControlTypeId,
};

use crate::classic::forms::{BUTTON, begins, clicks, only};
use crate::post::place_in;

#[test]
fn a_click_presses_an_item_of_a_bar_or_a_menu_and_of_a_table_only_a_button() {
    for above in [
        UIA_MenuControlTypeId,
        UIA_MenuBarControlTypeId,
        UIA_ToolBarControlTypeId,
        UIA_StatusBarControlTypeId,
    ] {
        assert!(clicks(UIA_MenuItemControlTypeId, above), "{above:?}");
    }
    for table in [UIA_TableControlTypeId, UIA_DataGridControlTypeId] {
        assert!(clicks(UIA_ButtonControlTypeId, table), "{table:?}");
        assert!(!clicks(UIA_DataItemControlTypeId, table), "{table:?}");
    }
    // The button of a combo box opens its list, which takes the mouse.
    for other in [UIA_ComboBoxControlTypeId, UIA_PaneControlTypeId] {
        assert!(!clicks(UIA_ButtonControlTypeId, other), "{other:?}");
    }
}

#[test]
fn a_button_is_told_by_its_class_in_any_case() {
    // Of .NET Framework, and of .NET 11.
    assert!(begins("WindowsForms10.BUTTON.app.0.22d7f42_r8_ad1", BUTTON));
    assert!(begins("WindowsForms10.Button.app.0.22d7f42_r8_ad1", BUTTON));
    for other in [
        "Button",
        "WindowsForms10.Window.8.app.0.2bf8098_r8_ad1",
        "é",
    ] {
        assert!(!begins(other, BUTTON), "{other}");
    }
}

#[test]
fn the_window_of_an_item_is_the_only_one_where_the_item_is() {
    let at = |wanted: &'static [i32]| move |window| wanted.contains(&window).then_some(7);
    // The item of an open menu is outside the bar that opened it.
    assert_eq!(only([1, 2], at(&[2])), Some((2, 7)));
    assert_eq!(only([1, 2], at(&[1])), Some((1, 7)));
    // A menu opened by a right click is the window above its items as well.
    assert_eq!(only([2, 2], at(&[2])), Some((2, 7)));
    // A menu open over a toolbar: the click could press either.
    assert_eq!(only([1, 2], at(&[1, 2])), None);
    assert_eq!(only([1, 2], at(&[])), None);
    assert_eq!(place_in(HWND::default(), 0, 0), None);
}
