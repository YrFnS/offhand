use offhand_core::perception::{Role, Snapshot};
use offhand_core::platform::{ElementHandle, RawElement};
use windows::Win32::UI::Accessibility::{
    UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId, UIA_HeaderItemControlTypeId,
    UIA_ListItemControlTypeId, UIA_TabItemControlTypeId, UIA_TreeItemControlTypeId,
};
use windows::core::{Error, HRESULT};

use crate::act::{Failed, unsupported};
use crate::classic::{
    By, CHOICE_LOST, CLOSED, Kind, LOST, NO_OPTION, NO_SUCH_OPTION, NOT_OPENED, by,
};
use crate::mapping::{Properties, capabilities, setting};

#[test]
fn a_name_that_no_option_has_is_said_to_be_that() {
    for (code, said) in [
        (NO_SUCH_OPTION, NO_OPTION),
        (NOT_OPENED, CLOSED),
        (CHOICE_LOST, LOST),
    ] {
        let failed = Failed::from(Error::from_hresult(HRESULT(code as i32)));
        assert_eq!(failed, unsupported(said));
    }
}

/// All but `Options`.
const KINDS: [Kind; 6] = [
    Kind::List,
    Kind::Combo,
    Kind::Tab,
    Kind::View,
    Kind::Header,
    Kind::Tree,
];

#[test]
fn an_item_is_chosen_by_what_tells_its_app() {
    for (role, kind, wanted) in [
        (UIA_TabItemControlTypeId, Kind::Tab, By::Tabs),
        (UIA_ListItemControlTypeId, Kind::List, By::List),
        (UIA_ListItemControlTypeId, Kind::Options, By::Combo),
        // Its Select tells the app; its Invoke is a double click by mouse.
        (UIA_ListItemControlTypeId, Kind::View, By::Select),
        (UIA_TreeItemControlTypeId, Kind::Tree, By::Uia),
        // Its Invoke is a click by mouse, which would move the pointer.
        (UIA_HeaderItemControlTypeId, Kind::Header, By::Hand),
        // The check box a list draws is set by a click by mouse.
        (UIA_CheckBoxControlTypeId, Kind::View, By::Hand),
        (UIA_CheckBoxControlTypeId, Kind::Tree, By::Hand),
        // Windows Forms answers for the check boxes of its checked list box.
        (UIA_CheckBoxControlTypeId, Kind::List, By::Uia),
    ] {
        assert_eq!(by(role, kind, false), wanted, "{role:?} in {kind:?}");
    }
}

#[test]
fn a_control_with_a_provider_of_its_own_is_left_to_it() {
    // It told its app itself, and would be told twice.
    let roles = [
        UIA_TabItemControlTypeId,
        UIA_ListItemControlTypeId,
        UIA_CheckBoxControlTypeId,
        UIA_TreeItemControlTypeId,
    ];
    for role in roles {
        for kind in KINDS {
            assert_eq!(by(role, kind, true), By::Uia, "{role:?} in {kind:?}");
        }
    }
    // Its Select tells the app too, and its Invoke does nothing.
    let option = by(UIA_ListItemControlTypeId, Kind::Options, true);
    assert_eq!(option, By::Select);
}

#[test]
fn a_combo_box_for_a_card_number_shows_no_value() {
    // Any text may go into it, as into a field of that name.
    let setting = setting(UIA_ComboBoxControlTypeId, "Win32", Some(false), true);
    let mut combo = RawElement::new(ElementHandle(1), Role::ComboBox, "Card number");
    combo.value = Some("4111 1111 1111 1111".to_owned());
    combo.capabilities = capabilities(&Properties {
        setting,
        ..Properties::default()
    });
    let snapshot = Snapshot::from_tree(combo);
    assert_eq!(snapshot.element(1).expect("it is listed").value, None);
}
