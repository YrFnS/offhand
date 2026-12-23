//! `plan` on elements as AT-SPI says them, with no bus: what each action
//! comes to, what an element that lacks it is told, and that what
//! `snapshot` promises (`capabilities`) is what `act` can plan.

use offhand_core::actions::Direction;
use offhand_core::error::ErrorCode;
use offhand_core::platform::ElementAction;

use crate::act::{Plan, plan};
use crate::mapping::Facts;
use crate::tree_tests::{ENTRY, SHOWN};

const EXPANDABLE: u64 = 1 << 9;
const SELECTABLE: u64 = 1 << 22;
/// Focusable, showing and visible, and neither sensitive nor enabled.
const GREYED: u64 = 1_107_298_304;
/// Enabled, sensitive, showing and visible, and not focusable.
const PLAIN: u64 = 1_124_075_776 & !(1 << 11);

/// The facts of an element as the app says them, with the names of its actions.
fn facts(role: u32, states: u64, offers: &[&str], actions: &[&str], parent: bool) -> Facts {
    let mut facts = Facts {
        role,
        states,
        parent_selects: parent,
        actions: actions.iter().map(|name| (*name).to_owned()).collect(),
        ..Facts::default()
    };
    let offers: Vec<String> = offers
        .iter()
        .map(|last| format!("org.a11y.atspi.{last}"))
        .collect();
    facts.offer(&offers);
    facts
}

#[test]
fn a_capability_is_a_promise_that_the_action_can_be_planned() {
    let kinds = [
        facts(43, SHOWN, &["Action", "Component"], &["click"], false),
        facts(11, SHOWN, &["Action"], &["press"], false),
        facts(7, SHOWN, &["Action", "Component"], &["click"], false),
        facts(130, SHOWN, &["Action"], &["toggle"], false),
        facts(62, SHOWN | EXPANDABLE, &["Action"], &["activate"], false),
        facts(
            56,
            SHOWN | EXPANDABLE | SELECTABLE,
            &["Action"],
            &["expand or contract"],
            true,
        ),
        facts(32, SHOWN | SELECTABLE, &["Component"], &[], true),
        facts(32, SHOWN | SELECTABLE, &["Component"], &[], false),
        facts(
            61,
            ENTRY,
            &["Action", "EditableText", "Component"],
            &["activate"],
            false,
        ),
        facts(61, ENTRY & !(1 << 7), &["EditableText"], &[], false),
        facts(51, SHOWN, &["Value"], &[], false),
        facts(42, SHOWN, &["Value"], &[], false),
        facts(29, SHOWN, &["Text"], &[], false),
    ];
    for one in &kinds {
        let can = one.capabilities();
        let asked = [
            (can.press, ElementAction::Press),
            (can.toggle, ElementAction::Toggle),
            (can.expand, ElementAction::Expand),
            (can.select, ElementAction::Select),
            (can.focus, ElementAction::Focus),
            (can.set_value, ElementAction::SetValue("7".to_owned())),
        ];
        for (promised, action) in asked {
            let planned = plan(one, &action, true);
            assert_eq!(
                planned.is_ok(),
                promised,
                "role {} {action:?}: {planned:?}",
                one.role
            );
        }
    }
    let row = &kinds[6];
    assert_eq!(
        plan(row, &ElementAction::Press, true),
        Ok(Plan::Select(false, None))
    );
}

#[test]
fn what_an_element_lacks_is_unsupported_and_names_it() {
    let button = facts(43, SHOWN, &["Action", "Component"], &["click"], false);
    let entry = facts(
        61,
        ENTRY,
        &["Action", "Component", "EditableText"],
        &["activate"],
        false,
    );
    let fixed = facts(61, ENTRY & !(1 << 7), &["EditableText"], &[], false);
    let folder = facts(
        56,
        SHOWN | EXPANDABLE,
        &["Action"],
        &["expand or contract"],
        false,
    );
    let slider = facts(51, SHOWN, &["Value", "Component"], &[], false);
    let label = facts(29, PLAIN, &["Text", "Component"], &[], false);
    let greyed = facts(43, GREYED, &["Action"], &["click"], false);
    let set = |text: &str| ElementAction::SetValue(text.to_owned());
    let scroll = ElementAction::Scroll {
        direction: Direction::Down,
        amount: 3,
    };
    for (one, action, says) in [
        (&label, ElementAction::Press, "no click or press action"),
        // Enter, which submits a form, is not a click.
        (&entry, ElementAction::Press, "no click or press action"),
        (&button, ElementAction::Toggle, "cannot be toggled"),
        (&button, ElementAction::Expand, "cannot be expanded"),
        (&folder, ElementAction::Select, "cannot be selected"),
        (&label, ElementAction::Focus, "cannot take keyboard focus"),
        (&fixed, set("x"), "read-only"),
        (&button, set("x"), "no value that can be set"),
        (&slider, set("tall"), "not one"),
        (&slider, set("inf"), "not one"),
        (&slider, scroll, "no call that scrolls"),
        (&greyed, ElementAction::Press, "disabled"),
        (&greyed, set("x"), "disabled"),
    ] {
        let failed = plan(one, &action, true).expect_err("the element lacks it");
        assert_eq!(failed.code, ErrorCode::Unsupported, "{action:?}");
        assert!(
            failed.message.contains(says),
            "{action:?}: {}",
            failed.message
        );
    }
}
