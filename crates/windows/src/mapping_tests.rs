use offhand_core::perception::{Bounds, Capabilities, Role, State};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Accessibility::{
    ExpandCollapseState_Collapsed, ExpandCollapseState_Expanded, ExpandCollapseState_LeafNode,
    ExpandCollapseState_PartiallyExpanded, ToggleState_Indeterminate, ToggleState_Off,
    ToggleState_On, UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID, UIA_CheckBoxControlTypeId,
    UIA_ComboBoxControlTypeId, UIA_CustomControlTypeId, UIA_DataGridControlTypeId,
    UIA_DataItemControlTypeId, UIA_DocumentControlTypeId, UIA_EditControlTypeId,
    UIA_GroupControlTypeId, UIA_HyperlinkControlTypeId, UIA_ImageControlTypeId,
    UIA_ListControlTypeId, UIA_ListItemControlTypeId, UIA_MenuBarControlTypeId,
    UIA_MenuControlTypeId, UIA_MenuItemControlTypeId, UIA_PaneControlTypeId,
    UIA_RadioButtonControlTypeId, UIA_ScrollBarControlTypeId, UIA_SliderControlTypeId,
    UIA_SpinnerControlTypeId, UIA_SplitButtonControlTypeId, UIA_TabControlTypeId,
    UIA_TabItemControlTypeId, UIA_TableControlTypeId, UIA_TextControlTypeId, UIA_TreeControlTypeId,
    UIA_TreeItemControlTypeId, UIA_WindowControlTypeId,
};

use crate::mapping::{
    Properties, Setting, app_name, bounds, capabilities, content, role, role_in_page, same_program,
    setting, state, value_may_be_read,
};

#[test]
fn each_control_type_core_knows_gets_its_role() {
    let expected = [
        (UIA_ButtonControlTypeId, Role::Button),
        (UIA_SplitButtonControlTypeId, Role::Button),
        (UIA_HyperlinkControlTypeId, Role::Link),
        (UIA_EditControlTypeId, Role::TextField),
        (UIA_CheckBoxControlTypeId, Role::CheckBox),
        (UIA_RadioButtonControlTypeId, Role::RadioButton),
        (UIA_ComboBoxControlTypeId, Role::ComboBox),
        (UIA_ListControlTypeId, Role::List),
        (UIA_ListItemControlTypeId, Role::ListItem),
        (UIA_DataItemControlTypeId, Role::ListItem),
        (UIA_TableControlTypeId, Role::Table),
        (UIA_DataGridControlTypeId, Role::Table),
        (UIA_MenuControlTypeId, Role::Menu),
        (UIA_MenuBarControlTypeId, Role::Menu),
        (UIA_MenuItemControlTypeId, Role::MenuItem),
        (UIA_TabItemControlTypeId, Role::Tab),
        (UIA_TreeItemControlTypeId, Role::TreeItem),
        (UIA_SliderControlTypeId, Role::Slider),
        (UIA_WindowControlTypeId, Role::Window),
        (UIA_GroupControlTypeId, Role::Group),
        (UIA_PaneControlTypeId, Role::Group),
        (UIA_TextControlTypeId, Role::Text),
        (UIA_ImageControlTypeId, Role::Image),
        (UIA_DocumentControlTypeId, Role::Document),
    ];
    for (control_type, wanted) in expected {
        assert_eq!(role(control_type), wanted, "{control_type:?}");
    }
}

#[test]
fn a_heading_of_a_page_is_told_by_its_aria_role_and_a_field_stays_one() {
    let of = |control_type| role_in_page(control_type, (Some("heading"), "News"));
    assert_eq!(of(UIA_TextControlTypeId), Role::Heading);
    assert_eq!(of(UIA_GroupControlTypeId), Role::Heading);
    assert_eq!(of(UIA_EditControlTypeId), Role::TextField);
    for not in [(None, "News"), (Some("heading"), "4111 1111")] {
        assert_eq!(role_in_page(UIA_TextControlTypeId, not), Role::Text);
    }
}

#[test]
fn a_control_type_with_no_match_is_other() {
    for control_type in [
        UIA_CustomControlTypeId,
        UIA_ScrollBarControlTypeId,
        UIA_TabControlTypeId,
        UIA_TreeControlTypeId,
        UIA_CONTROLTYPE_ID(0), // not a control type at all
        UIA_CONTROLTYPE_ID(59_999),
    ] {
        assert_eq!(role(control_type), Role::Other, "{control_type:?}");
    }
}

#[test]
fn an_element_with_no_pattern_has_plain_state_and_no_capability() {
    let disabled = Properties::default();
    assert_eq!(
        state(&disabled),
        State {
            enabled: false,
            ..State::default()
        }
    );
    assert_eq!(capabilities(&disabled), Capabilities::default());

    let focused_field = Properties {
        enabled: true,
        has_keyboard_focus: true,
        keyboard_focusable: true,
        password: true,
        ..Properties::default()
    };
    assert_eq!(
        state(&focused_field),
        State {
            focused: true,
            password: true,
            ..State::default()
        }
    );
    assert_eq!(
        capabilities(&focused_field),
        Capabilities {
            focus: true,
            ..Capabilities::default()
        }
    );
}

#[test]
fn a_value_is_read_only_outside_a_password_field() {
    let read = |password, value_read_only| {
        value_may_be_read(&Properties {
            password,
            value_read_only,
            ..Properties::default()
        })
    };
    assert!(read(false, Some(false)));
    assert!(read(false, Some(true)));
    assert!(!read(false, None));
    assert!(!read(true, Some(false)));
    assert!(!read(true, Some(true)));
}

#[test]
fn a_mixed_toggle_is_neither_checked_nor_unchecked() {
    let checked = |toggle| {
        state(&Properties {
            toggle,
            ..Properties::default()
        })
        .checked
    };
    assert_eq!(checked(None), None);
    assert_eq!(checked(Some(ToggleState_On)), Some(true));
    assert_eq!(checked(Some(ToggleState_Off)), Some(false));
    // Core tells it from an element that cannot be checked by `toggle`.
    assert_eq!(checked(Some(ToggleState_Indeterminate)), None);
}

#[test]
fn a_leaf_node_and_a_partly_expanded_element_are_neither_expanded_nor_collapsed() {
    let expanded = |expand_collapse| {
        state(&Properties {
            expand_collapse,
            ..Properties::default()
        })
        .expanded
    };
    assert_eq!(expanded(None), None);
    assert_eq!(expanded(Some(ExpandCollapseState_Expanded)), Some(true));
    assert_eq!(expanded(Some(ExpandCollapseState_Collapsed)), Some(false));
    // Core tells the two apart by `expand`, which only the second has.
    assert_eq!(expanded(Some(ExpandCollapseState_PartiallyExpanded)), None);
    assert_eq!(expanded(Some(ExpandCollapseState_LeafNode)), None);
}

#[test]
fn toggle_expand_and_select_each_follow_their_own_pattern() {
    let none = Properties::default();
    let only = |toggle, expand, select| Capabilities {
        // Each of the two patterns is also a way to press.
        press: toggle || select,
        toggle,
        expand,
        select,
        ..Capabilities::default()
    };
    let toggles = Some(ToggleState_Indeterminate);
    let toggle = capabilities(&Properties {
        toggle: toggles,
        ..none
    });
    assert_eq!(toggle, only(true, false, false));
    let selected = Some(false);
    let select = capabilities(&Properties { selected, ..none });
    assert_eq!(select, only(false, false, true));
    for (state, expands) in [
        (ExpandCollapseState_Collapsed, true),
        (ExpandCollapseState_Expanded, true),
        (ExpandCollapseState_PartiallyExpanded, true),
        (ExpandCollapseState_LeafNode, false),
    ] {
        let expand_collapse = Some(state);
        let expand = capabilities(&Properties {
            expand_collapse,
            ..none
        });
        assert_eq!(expand, only(false, expands, false), "{state:?}");
    }
}

#[test]
fn invoking_toggling_or_selecting_makes_an_element_pressable() {
    let press = |properties: Properties| capabilities(&properties).press;
    assert!(press(Properties {
        invoke: true,
        ..Properties::default()
    }));
    assert!(press(Properties {
        toggle: Some(ToggleState_Off),
        ..Properties::default()
    }));
    assert!(press(Properties {
        selected: Some(false),
        ..Properties::default()
    }));
    // Expanding is not pressing.
    assert!(!press(Properties {
        expand_collapse: Some(ExpandCollapseState_Collapsed),
        ..Properties::default()
    }));
}

#[test]
fn selection_state_passes_through() {
    let selected = Properties {
        selected: Some(true),
        ..Properties::default()
    };
    assert_eq!(state(&selected).selected, Some(true));
}

#[test]
fn only_a_value_that_its_app_takes_can_be_set() {
    let read = |control_type, framework, read_only, text| {
        let setting = setting(control_type, framework, read_only, text);
        let properties = Properties {
            setting,
            ..Properties::default()
        };
        let can = capabilities(&properties);
        assert_eq!(can.set_value, setting != Setting::Nothing);
        assert_eq!(can.chosen, setting == Setting::Option);
        assert_eq!(can.option_or_text, setting == Setting::OptionOrText);
        setting
    };
    let edit = UIA_EditControlTypeId;
    for framework in ["Win32", "WPF", "Chrome"] {
        assert_eq!(read(edit, framework, Some(true), true), Setting::Nothing);
        assert_eq!(read(edit, framework, None, true), Setting::Nothing);
        assert_eq!(read(edit, framework, Some(false), true), Setting::Text);
    }
    // Outside a browser an app's word is taken.
    let check = UIA_CheckBoxControlTypeId;
    assert_eq!(read(check, "WPF", Some(false), false), Setting::Text);
    let slider = UIA_SliderControlTypeId;
    assert_eq!(read(slider, "WPF", Some(false), false), Setting::Text);
    // An older combo box tells its app of the option chosen, so the safety
    // gate judges its name, also where any text can be typed.
    let combo = UIA_ComboBoxControlTypeId;
    for framework in ["Win32", "WinForm", "WPF", ""] {
        for text in [false, true] {
            let read = read(combo, framework, Some(false), text);
            assert_eq!(read, Setting::OptionOrText, "{framework} {text}");
        }
        assert_eq!(read(combo, framework, Some(true), false), Setting::Nothing);
    }
    // As Edge 159 lists a page's controls, all said to be writable.
    for (control_type, text, does) in [
        (UIA_ComboBoxControlTypeId, true, Setting::Text),
        (UIA_ComboBoxControlTypeId, false, Setting::Option),
        (UIA_SpinnerControlTypeId, true, Setting::Text),
        (UIA_SliderControlTypeId, false, Setting::Slider),
        // A part of a date, a date, a time and a colour.
        (UIA_SpinnerControlTypeId, false, Setting::Nothing),
        (edit, false, Setting::PageDate),
        (UIA_GroupControlTypeId, false, Setting::PageDate),
        (UIA_ButtonControlTypeId, false, Setting::Nothing),
        (UIA_RadioButtonControlTypeId, false, Setting::Nothing),
        (check, false, Setting::Nothing),
        (UIA_ListControlTypeId, false, Setting::Nothing),
    ] {
        let read = read(control_type, "Chrome", Some(false), text);
        assert_eq!(read, does, "{control_type:?} {text}");
    }
}

#[test]
fn the_paragraph_mark_that_ends_a_rich_edit_fields_value_is_not_content() {
    let field = |value: &str| content(UIA_EditControlTypeId, "Win32", value.to_owned());
    // As Character Map's field read, empty and after `set #4 "hello"`.
    assert_eq!(field("\r"), "");
    assert_eq!(field("hello\r"), "hello");
    // Only the one mark goes: a value that ends in a line break keeps it,
    // and the breaks inside a value stay.
    assert_eq!(field("hello\r\r"), "hello\r");
    assert_eq!(field("one\rtwo\r"), "one\rtwo");
    // A standard edit field has no mark, and its line break is no lone
    // carriage return.
    assert_eq!(field(""), "");
    assert_eq!(field("hello"), "hello");
    assert_eq!(field("hello\r\n"), "hello\r\n");
    assert_eq!(field("hello\n"), "hello\n");
    // A document is a text field of many lines.
    let document = content(UIA_DocumentControlTypeId, "Win32", "a\rb\r".to_owned());
    assert_eq!(document, "a\rb");
}

#[test]
fn a_value_that_is_no_system_text_fields_is_kept_whole() {
    // Another framework's field ends its story with no mark, so a carriage
    // return at its end is a line break someone made.
    for framework in ["XAML", "WPF", "Chrome", ""] {
        let kept = content(UIA_EditControlTypeId, framework, "hello\r".to_owned());
        assert_eq!(kept, "hello\r", "{framework}");
    }
    // And what is no text field has no story.
    for other in [UIA_ComboBoxControlTypeId, UIA_ListItemControlTypeId] {
        assert_eq!(content(other, "Win32", "Arial\r".to_owned()), "Arial\r");
    }
}

#[test]
fn a_scrollable_element_can_be_scrolled() {
    let scrollable = Properties {
        scrollable: true,
        ..Properties::default()
    };
    assert!(capabilities(&scrollable).scroll);
}

#[test]
fn a_rectangle_becomes_bounds_with_signed_origin() {
    let left_monitor = RECT {
        left: -1280,
        top: -20,
        right: -480,
        bottom: 580,
    };
    assert_eq!(
        bounds(left_monitor),
        Some(Bounds {
            x: -1280,
            y: -20,
            width: 800,
            height: 600,
        })
    );
}

#[test]
fn a_rectangle_that_covers_nothing_has_no_bounds() {
    let empty = RECT::default();
    let flat = RECT {
        left: 10,
        top: 10,
        right: 200,
        bottom: 10,
    };
    let inverted = RECT {
        left: 10,
        top: 10,
        right: 5,
        bottom: 50,
    };
    let overflowing = RECT {
        left: i32::MIN,
        top: 0,
        right: i32::MAX,
        bottom: 10,
    };
    for rect in [empty, flat, inverted, overflowing] {
        assert_eq!(bounds(rect), None, "{rect:?}");
    }
}

#[test]
fn an_app_is_named_by_its_file_without_the_extension() {
    assert_eq!(app_name(r"C:\Windows\System32\charmap.exe"), "charmap");
    assert_eq!(app_name(r"D:\Tools\My App.v2.exe"), "My App.v2");
    assert_eq!(app_name("notepad"), "notepad");
    assert_eq!(app_name(""), "");
}

#[test]
fn two_paths_are_the_same_program_by_file_name_whatever_the_case_or_folder() {
    let own = r"C:\Program Files\offhand\offhand.exe";
    assert!(same_program(own, own));
    assert!(same_program(own, r"D:\Copies\OFFHAND.EXE"));
    assert!(same_program(own, "offhand.exe"));
    assert!(same_program(r"C:\a\Büro.exe", r"C:\b\BÜRO.EXE"));

    assert!(!same_program(own, r"C:\Program Files\offhand\offhand2.exe"));
    assert!(!same_program(
        own,
        r"C:\Program Files\offhand.exe\other.exe"
    ));
    assert!(!same_program(own, r"C:\Program Files\offhand\offhand"));
    assert!(!same_program(own, ""));
    assert!(!same_program("", ""));
}
