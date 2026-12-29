use offhand_core::actions::Direction;
use offhand_core::error::ErrorCode;
use offhand_core::platform::ElementAction;
use windows::Win32::Foundation::{E_ACCESSDENIED, E_FAIL};
use windows::Win32::UI::Accessibility::{
    ScrollAmount_NoAmount, ScrollAmount_SmallDecrement, ScrollAmount_SmallIncrement,
    ToggleState_Off, UIA_E_ELEMENTNOTAVAILABLE, UIA_E_ELEMENTNOTENABLED, UIA_E_INVALIDOPERATION,
    UIA_E_NOTSUPPORTED, UIA_E_TIMEOUT,
};
use windows::core::{BSTR, Error, HRESULT};

use crate::act::{Failed, Press, may_act, press, scroll_calls, string};
use crate::mapping::Properties;

fn code_of(os: u32) -> Option<ErrorCode> {
    match Failed::from(Error::from_hresult(HRESULT(os as i32))) {
        Failed::Element(code, _) => Some(code),
        Failed::Os(_) => None,
    }
}

/// Why `may_act` refuses, or None when it does not. Every refusal is
/// `unsupported`.
fn refusal(
    action: &ElementAction,
    properties: &Properties,
    in_front: bool,
    setting_off: bool,
) -> Option<&'static str> {
    match may_act(action, properties, in_front, setting_off) {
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
                let why = refusal(action, &button, in_front, setting_off);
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
    // One that `mapping::PRESSED_BEHIND` holds.
    let measured = Properties {
        pressed_behind: true,
        ..invoke_and_select
    };
    // Each with the pattern its press goes through, and whether that press
    // is taken to bring a window that is not in front forward.
    let shapes = [
        (invoke_and_select, Press::Invoke, true),
        (measured, Press::Invoke, false),
        (invoke_alone, Press::Invoke, false),
        (toggle, Press::Toggle, false),
        (select_alone, Press::Select, false),
    ];
    for (properties, through, comes_forward) in shapes {
        assert_eq!(press(&properties), Some(through));
        for in_front in [false, true] {
            for setting_off in [false, true] {
                let why = refusal(&ElementAction::Press, &properties, in_front, setting_off);
                let case = format!(
                    "{through:?}, selectable {}, measured {}, in front {in_front}, setting off \
                     {setting_off}",
                    properties.selected.is_some(),
                    properties.pressed_behind
                );
                let may = in_front || (setting_off && !comes_forward);
                assert_eq!(why.is_none(), may, "{case}");
                let Some(why) = why else { continue };
                // The setting comes first: while it is on, every press is refused.
                let blames_the_press = why.contains("pressing this element behind");
                assert_eq!(blames_the_press, setting_off, "{case}: {why}");
            }
        }
    }
}

#[test]
fn a_press_prefers_invoke_then_toggle_then_select() {
    let all = Properties {
        invoke: true,
        toggle: Some(ToggleState_Off),
        selected: Some(false),
        ..Properties::default()
    };
    assert_eq!(press(&all), Some(Press::Invoke));
    let no_invoke = Properties {
        invoke: false,
        ..all
    };
    assert_eq!(press(&no_invoke), Some(Press::Toggle));
    let only_select = Properties {
        toggle: None,
        ..no_invoke
    };
    assert_eq!(press(&only_select), Some(Press::Select));
    assert_eq!(press(&Properties::default()), None);
}

#[test]
fn a_press_exists_exactly_when_the_snapshot_says_so() {
    for invoke in [false, true] {
        for toggle in [None, Some(ToggleState_Off)] {
            for selected in [None, Some(true)] {
                let properties = Properties {
                    invoke,
                    toggle,
                    selected,
                    ..Properties::default()
                };
                assert_eq!(
                    press(&properties).is_some(),
                    crate::mapping::capabilities(&properties).press
                );
            }
        }
    }
}

#[test]
fn a_scroll_is_one_small_step_per_unit_of_amount() {
    let calls = |direction| -> Vec<_> {
        scroll_calls(direction, 3, true, true)
            .expect("both axes scroll")
            .collect()
    };
    let none = ScrollAmount_NoAmount;
    assert_eq!(
        calls(Direction::Up),
        [(none, ScrollAmount_SmallDecrement); 3]
    );
    assert_eq!(
        calls(Direction::Down),
        [(none, ScrollAmount_SmallIncrement); 3]
    );
    assert_eq!(
        calls(Direction::Left),
        [(ScrollAmount_SmallDecrement, none); 3]
    );
    assert_eq!(
        calls(Direction::Right),
        [(ScrollAmount_SmallIncrement, none); 3]
    );
    let nothing = scroll_calls(Direction::Down, 0, true, true).expect("both axes scroll");
    assert_eq!(nothing.count(), 0);
}

#[test]
fn a_direction_the_element_cannot_scroll_in_has_no_calls() {
    for direction in [Direction::Up, Direction::Down] {
        assert!(scroll_calls(direction, 1, true, false).is_none());
        assert!(scroll_calls(direction, 1, false, true).is_some());
    }
    for direction in [Direction::Left, Direction::Right] {
        assert!(scroll_calls(direction, 1, false, true).is_none());
        assert!(scroll_calls(direction, 1, true, false).is_some());
    }
}

#[test]
fn an_element_that_is_gone_is_a_stale_ref() {
    assert_eq!(
        code_of(UIA_E_ELEMENTNOTAVAILABLE),
        Some(ErrorCode::StaleRef)
    );
}

#[test]
fn an_element_that_cannot_do_it_is_unsupported() {
    assert_eq!(
        code_of(UIA_E_ELEMENTNOTENABLED),
        Some(ErrorCode::Unsupported)
    );
    assert_eq!(
        code_of(UIA_E_INVALIDOPERATION),
        Some(ErrorCode::Unsupported)
    );
    assert_eq!(code_of(UIA_E_NOTSUPPORTED), Some(ErrorCode::Unsupported));
    // A pattern that came back empty.
    assert_eq!(Failed::from(Error::empty()), {
        Failed::Element(
            ErrorCode::Unsupported,
            "the element no longer offers this action; take a new snapshot",
        )
    });
}

#[test]
fn any_other_failure_stays_the_systems_own() {
    assert_eq!(code_of(UIA_E_TIMEOUT), None);
    assert_eq!(code_of(E_ACCESSDENIED.0 as u32), None);
    assert_eq!(code_of(E_FAIL.0 as u32), None);
}

#[test]
fn an_empty_text_is_a_string_and_no_null_pointer() {
    assert!(BSTR::from("").into_raw().is_null());
    for text in ["", "Row 12"] {
        let sent = string(text).into_raw();
        assert!(!sent.is_null(), "{text:?}");
        // SAFETY: the pointer is the one `into_raw` gave up just above.
        assert_eq!(unsafe { BSTR::from_raw(sent) }, text);
    }
}
