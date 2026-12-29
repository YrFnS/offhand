use offhand_core::actions::Direction;
use offhand_core::error::ErrorCode;
use offhand_core::platform::ElementAction;
use windows::Win32::UI::Accessibility::{
    ToggleState_Off, UIA_ListItemControlTypeId, UIA_TabItemControlTypeId, UIA_TreeItemControlTypeId,
};

use crate::act::{Failed, Press, press};
use crate::behind::{Above, FORMS, PRESSED_BEHIND, as_measured, listed, may_act};
use crate::mapping::{CHROMIUM, GECKO, Properties, SYSTEM_CONTROLS};

/// Above an element that is in no drop-down list and whose control answers
/// UI Automation itself.
const PLAIN: Above = Above {
    combo_box: false,
    in_window: true,
    owned: false,
    own_provider: true,
};

/// Why `may_act` refuses, or None when it does not. Every refusal is
/// `unsupported`. `above` is what is read above the element, when asked.
fn refusal(
    action: &ElementAction,
    properties: &Properties,
    (in_front, setting_off): (bool, bool),
    above: Option<Above>,
) -> Option<&'static str> {
    match may_act(action, properties, in_front, setting_off, || above) {
        Ok(()) => None,
        Err(Failed::Element(ErrorCode::Unsupported, why)) => Some(why),
        Err(other) => panic!("{action:?} is refused as unsupported, not {other:?}"),
    }
}

#[test]
fn only_taking_focus_needs_the_window_in_front_once_auto_set_focus_is_off() {
    let button = Properties {
        invoke: true,
        ..Properties::default()
    };
    let actions = [
        ElementAction::Press,
        ElementAction::Focus,
        ElementAction::SetValue("x".to_owned()),
        ElementAction::Scroll {
            direction: Direction::Down,
            amount: 1,
        },
        ElementAction::Toggle,
        ElementAction::Expand,
        ElementAction::Collapse,
        ElementAction::Select,
    ];
    for action in &actions {
        // Every action by name: a new one stops the build here, and then
        // belongs in `actions` too.
        let leaves_the_front_alone = match action {
            ElementAction::Press
            | ElementAction::SetValue(_)
            | ElementAction::Scroll { .. }
            | ElementAction::Toggle
            | ElementAction::Expand
            | ElementAction::Collapse
            | ElementAction::Select => true,
            ElementAction::Focus => false,
        };
        for in_front in [false, true] {
            for setting_off in [false, true] {
                let may = in_front || (setting_off && leaves_the_front_alone);
                let why = refusal(action, &button, (in_front, setting_off), None);
                let case = format!("{action:?}, in front {in_front}, setting off {setting_off}");
                assert_eq!(why.is_none(), may, "{case}");
                let Some(why) = why else { continue };
                assert!(why.contains("not in front"), "{case}: {why}");
                let blames_focus = why.contains("taking focus would bring it to the front");
                assert_eq!(blames_focus, !leaves_the_front_alone, "{case}: {why}");
            }
        }
    }
}

#[test]
fn a_press_behind_is_refused_when_it_would_invoke_what_can_also_be_selected() {
    let invoke_alone = Properties {
        invoke: true,
        ..Properties::default()
    };
    let invoke_and_select = Properties {
        selected: Some(false),
        ..invoke_alone
    };
    let toggle = Properties {
        toggle: Some(ToggleState_Off),
        ..Properties::default()
    };
    let select_alone = Properties {
        selected: Some(false),
        ..Properties::default()
    };
    // One of a pair of `PRESSED_BEHIND`.
    let of_a_pair = Properties {
        pressed_behind: true,
        ..invoke_and_select
    };
    let in_a_combo_box = Above {
        combo_box: true,
        ..PLAIN
    };
    let in_another_window = Above {
        in_window: false,
        ..PLAIN
    };
    // As an item of a dialog is, and of a list a control dropped down in a
    // window it owns.
    let in_an_owned_window = Above {
        owned: true,
        ..PLAIN
    };
    // As a list view item of Windows Forms on .NET Framework is.
    let stood_in_for = Above {
        own_provider: false,
        ..PLAIN
    };
    // Each with what is above it and the pattern its press goes through,
    // and whether that press is taken to bring a window that is not in
    // front forward.
    let shapes = [
        (invoke_and_select, None, Press::Invoke, true),
        // Nothing above it lets one through that is of no pair.
        (invoke_and_select, Some(PLAIN), Press::Invoke, true),
        (of_a_pair, Some(PLAIN), Press::Invoke, false),
        // What is above it could not be read.
        (of_a_pair, None, Press::Invoke, true),
        (of_a_pair, Some(in_a_combo_box), Press::Invoke, true),
        (of_a_pair, Some(in_another_window), Press::Invoke, true),
        (of_a_pair, Some(in_an_owned_window), Press::Invoke, true),
        (of_a_pair, Some(stood_in_for), Press::Invoke, true),
        (invoke_alone, None, Press::Invoke, false),
        (toggle, None, Press::Toggle, false),
        (select_alone, None, Press::Select, false),
    ];
    for (properties, above, through, comes_forward) in shapes {
        assert_eq!(press(&properties), Some(through));
        for in_front in [false, true] {
            for setting_off in [false, true] {
                let action = ElementAction::Press;
                let why = refusal(&action, &properties, (in_front, setting_off), above);
                let case = format!(
                    "{through:?}, selectable {}, of a pair {}, above it {above:?}, in front \
                     {in_front}, setting off {setting_off}",
                    properties.selected.is_some(),
                    properties.pressed_behind
                );
                let may = in_front || (setting_off && !comes_forward);
                assert_eq!(why.is_none(), may, "{case}");
                let Some(why) = why else { continue };
                // The setting comes first: while it is on, every press is refused.
                let blames_the_press = why.contains("behind the front window");
                assert_eq!(blames_the_press, setting_off, "{case}: {why}");
                // Only what was read says that the press would bring its
                // window forward: of what was not, nothing is known.
                let unread = setting_off && properties.pressed_behind && above.is_none();
                assert_eq!(why.contains("could not be read"), unread, "{case}: {why}");
                let known = why.contains("would bring its window forward");
                assert_eq!(known, setting_off && !unread, "{case}: {why}");
            }
        }
    }
}

/// What is above an element costs requests to its app, so it is asked only
/// where it decides: for a press behind, through Invoke, of a pair.
#[test]
fn what_is_above_an_element_is_asked_only_for_a_press_of_a_pair_behind() {
    let unlisted = Properties {
        invoke: true,
        selected: Some(false),
        ..Properties::default()
    };
    let of_a_pair = Properties {
        pressed_behind: true,
        ..unlisted
    };
    let asked = |action: &ElementAction, properties: &Properties, in_front: bool| {
        let mut asked = false;
        let above = || {
            asked = true;
            Some(PLAIN)
        };
        _ = may_act(action, properties, in_front, true, above);
        asked
    };
    let press = ElementAction::Press;
    assert!(asked(&press, &of_a_pair, false));
    assert!(!asked(&press, &of_a_pair, true));
    assert!(!asked(&press, &unlisted, false));
    assert!(!asked(&ElementAction::Select, &of_a_pair, false));
}

#[test]
fn only_what_was_read_above_an_element_and_is_plain_is_as_measured() {
    assert!(as_measured(PLAIN));
    for bits in 0..16 {
        let above = Above {
            combo_box: bits & 1 != 0,
            in_window: bits & 2 != 0,
            owned: bits & 8 != 0,
            own_provider: bits & 4 != 0,
        };
        assert_eq!(as_measured(above), above == PLAIN, "{above:?}");
    }
}

#[test]
fn only_the_pairs_of_framework_and_control_type_of_the_list_are_listed() {
    let (tree_item, list_item) = (UIA_TreeItemControlTypeId, UIA_ListItemControlTypeId);
    let pairs = [
        (FORMS, tree_item),
        (FORMS, list_item),
        (CHROMIUM, list_item),
    ];
    for (framework, control_type) in pairs {
        assert!(listed(framework, control_type), "{framework}");
    }
    // No framework is what the item of Character Map names that comes
    // forward, and what items name that do not.
    assert!(
        PRESSED_BEHIND
            .iter()
            .all(|(framework, _)| !framework.is_empty())
    );
    // Another framework, and a name that only begins or ends as one of the
    // list does: the whole name is the framework.
    let others = [
        "",
        "Unknown",
        "winform",
        "WinFormX",
        "WinFor",
        "XWinForm",
        "ChromeX",
        "Chrom",
        "WPF",
        SYSTEM_CONTROLS,
        GECKO,
    ];
    for control_type in [tree_item, list_item] {
        for framework in others {
            let case = format!("{framework:?} {}", control_type.0);
            assert!(!listed(framework, control_type), "{case}");
        }
    }
    // The same framework with a control type that is not of the list.
    assert!(!listed(CHROMIUM, tree_item));
    assert!(!listed(FORMS, UIA_TabItemControlTypeId));
}
