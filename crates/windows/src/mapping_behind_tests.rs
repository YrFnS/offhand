//! Which elements may be pressed through Invoke in a window that is not in
//! front, though they can be selected too.

use windows::Win32::UI::Accessibility::{
    UIA_ListItemControlTypeId, UIA_TabItemControlTypeId, UIA_TreeItemControlTypeId,
};

use crate::mapping::{CHROMIUM, FORMS, GECKO, PRESSED_BEHIND, SYSTEM_CONTROLS, pressed_behind};

#[test]
fn only_the_measured_pairs_of_framework_and_control_type_are_pressed_behind() {
    let (tree_item, list_item) = (UIA_TreeItemControlTypeId, UIA_ListItemControlTypeId);
    let measured = [
        (FORMS, tree_item),
        (FORMS, list_item),
        (CHROMIUM, list_item),
    ];
    for (framework, control_type) in measured {
        assert!(pressed_behind(framework, control_type), "{framework}");
    }
    // No framework is what the item of Character Map names that comes
    // forward, and what items name that do not.
    assert!(
        PRESSED_BEHIND
            .iter()
            .all(|(framework, _)| !framework.is_empty())
    );
    for control_type in [tree_item, list_item] {
        for framework in ["", "Unknown", "winform", "WPF", SYSTEM_CONTROLS, GECKO] {
            let case = format!("{framework:?} {}", control_type.0);
            assert!(!pressed_behind(framework, control_type), "{case}");
        }
    }
    // The same framework with a control type that was not measured.
    assert!(!pressed_behind(CHROMIUM, tree_item));
    assert!(!pressed_behind(FORMS, UIA_TabItemControlTypeId));
}
