//! The mapping, on the roles and states `gtk3-widget-factory` gave
//! (GTK 3.24, at-spi2-core 2.60) and on states it did not show.

use offhand_core::perception::{Bounds, Capabilities, Role, State};

use crate::mapping::{Facts, Held, listed, rectangle, role};

/// States as GTK 3 sent them, the high half shifted in.
const SHOWN: u64 = 1_124_075_776; // enabled, focusable, sensitive, showing, visible
const SHOWN_CHECKED: u64 = 1_124_075_792;
const SHOWN_MIXED: u64 = 1_124_075_520 | 1 << 32; // sensitive, not enabled
const GREYED: u64 = 1_107_298_304; // focusable, showing, visible
const GREYED_MIXED: u64 = 1_107_298_304 | 1 << 32;
const FRAME: u64 = 1_126_170_882; // active, enabled, resizable, sensitive, shown
const ENTRY: u64 = 1_191_192_960; // editable, single line, and SHOWN
const GREYED_ENTRY: u64 = 1_174_407_296;
const OFF_PAGE: u64 = 1_090_521_344; // enabled, sensitive, visible, not showing

fn bit(state: u32) -> u64 {
    1 << state
}

fn facts(role: u32, states: u64, offers: &[&str]) -> Facts {
    let mut facts = Facts {
        role,
        states,
        extents: Some((15, 396, 108, 21)),
        ..Facts::default()
    };
    let offers = offers.iter().map(|last| format!("org.a11y.atspi.{last}"));
    facts.offer(&offers.collect::<Vec<String>>());
    facts
}

/// `facts` with the actions its app named, in the order it numbers them.
fn naming(mut facts: Facts, names: &[&str]) -> Facts {
    facts.actions = names.iter().map(|name| (*name).to_owned()).collect();
    facts
}

const NONE: Capabilities = Capabilities {
    press: false,
    focus: false,
    set_value: false,
    chosen: false,
    option_or_text: false,
    typed: false,
    scroll: false,
    toggle: false,
    expand: false,
    select: false,
};

const PLAIN: State = State {
    enabled: true,
    focused: false,
    password: false,
    page_unread: false,
    page_withheld: false,
    elements_unread: false,
    checked: None,
    expanded: None,
    selected: None,
    scrolled: None,
    columns_unread: false,
    rows_unread: false,
    text_unread: false,
};

#[test]
fn every_role_has_a_core_role_and_an_unknown_one_is_other() {
    for (number, wanted) in [
        (43, Role::Button),
        (62, Role::Button),
        (88, Role::Link),
        (79, Role::TextField),
        (61, Role::TextField),
        (40, Role::TextField),
        (7, Role::CheckBox),
        (130, Role::CheckBox),
        (44, Role::RadioButton),
        (11, Role::ComboBox),
        (31, Role::List),
        (98, Role::List),
        (32, Role::ListItem),
        (55, Role::Table),
        (66, Role::Table),
        (33, Role::Menu),
        (35, Role::MenuItem),
        (37, Role::Tab),
        (91, Role::TreeItem),
        (51, Role::Slider),
        (23, Role::Window),
        (16, Role::Dialog),
        (39, Role::Group),
        (20, Role::Group),
        (29, Role::Text),
        (27, Role::Image),
        (82, Role::Document),
        // No core role: a spin button, a scroll bar, a table cell,
        // `invalid`, `unknown`, and a number AT-SPI has not given out.
        (52, Role::Other),
        (48, Role::Other),
        (56, Role::Other),
        (0, Role::Other),
        (67, Role::Other),
        (131, Role::Other),
        (u32::MAX, Role::Other),
    ] {
        assert_eq!(role(number), wanted, "{number}");
        assert_eq!(listed(number, "News"), wanted, "{number}");
    }
    assert_eq!(listed(83, "4111 1111"), Role::Text);
    // What reads the words of a text reads those of a heading.
    assert_eq!((role(83), listed(83, "News")), (Role::Text, Role::Heading));
}

#[test]
fn a_box_is_checked_not_checked_or_mixed_which_is_neither() {
    let presses = ["Action", "Component"];
    let boxed = |states| facts(7, states, &presses).state();
    let checked = |checked| State { checked, ..PLAIN };
    assert_eq!(boxed(SHOWN), checked(Some(false)));
    assert_eq!(boxed(SHOWN_CHECKED), checked(Some(true)));
    // GTK takes `enabled` from a mixed box and leaves it `sensitive`.
    assert_eq!(boxed(SHOWN_MIXED), checked(None));
    let greyed = State {
        enabled: false,
        ..PLAIN
    };
    assert_eq!(boxed(GREYED_MIXED), greyed);
    assert_eq!(boxed(GREYED).checked, Some(false));
    assert!(!boxed(GREYED).enabled);

    let pressed = Capabilities {
        press: true,
        focus: true,
        toggle: true,
        ..NONE
    };
    assert_eq!(
        naming(facts(7, SHOWN, &presses), &["click"]).capabilities(),
        pressed
    );
    // The roles that are checked without the state that says so, and a
    // toggle button, which is `pressed` where a box is `checked`.
    for checkable in [7, 8, 44, 45, 62, 130] {
        assert_eq!(facts(checkable, SHOWN, &[]).state().checked, Some(false));
    }
    assert_eq!(facts(62, SHOWN | bit(20), &[]).state().checked, Some(true));
    assert_eq!(facts(43, SHOWN | bit(20), &[]).state().checked, None);
    // Any role that says it can be checked, or is.
    assert_eq!(facts(35, SHOWN | bit(41), &[]).state().checked, Some(false));
    assert_eq!(facts(56, SHOWN | bit(4), &[]).state().checked, Some(true));
    assert_eq!(facts(43, SHOWN, &presses).state(), PLAIN);
}

#[test]
fn expanded_and_selected_are_said_only_of_what_can_be() {
    let state = |states| facts(91, states, &[]).state();
    assert_eq!((state(SHOWN).expanded, state(SHOWN).selected), (None, None));
    assert_eq!(state(SHOWN | bit(9)).expanded, Some(false));
    assert_eq!(state(SHOWN | bit(9) | bit(10)).expanded, Some(true));
    assert_eq!(state(SHOWN | bit(10)).expanded, Some(true));
    assert_eq!(state(SHOWN | bit(22)).selected, Some(false));
    assert_eq!(state(SHOWN | bit(22) | bit(23)).selected, Some(true));
    assert!(state(SHOWN | bit(12)).focused);

    // A row that says it can be expanded and selected promises neither
    // until it has an action that expands, and a parent that selects.
    let row = || facts(56, SHOWN | bit(9) | bit(22), &["Component", "Action"]);
    let promised = Capabilities {
        focus: true,
        ..NONE
    };
    assert_eq!(row().capabilities(), promised);
    let folds = naming(row(), &["expand or contract", "edit", "activate"]);
    let wanted = Capabilities {
        expand: true,
        ..promised
    };
    assert_eq!(folds.capabilities(), wanted);
    let mut selects = row();
    selects.parent_selects = true;
    let wanted = Capabilities {
        press: true,
        select: true,
        ..promised
    };
    assert_eq!(selects.capabilities(), wanted);
}

#[test]
fn a_value_is_text_or_a_number_and_a_passwords_is_never_read() {
    let edits = ["Action", "Component", "EditableText", "Text"];
    let entry = facts(61, ENTRY, &edits);
    assert_eq!(entry.held(), Held::Text);
    assert!(entry.capabilities().set_value && entry.state().enabled);
    let greyed = facts(61, GREYED_ENTRY, &edits);
    assert!(!greyed.state().enabled);
    // A label offers Text and not EditableText: its words are its name.
    let label = facts(29, SHOWN, &["Component", "Text"]);
    assert_eq!(label.held(), Held::Nothing);

    let slider = facts(51, SHOWN, &["Component", "Value"]);
    assert_eq!(slider.held(), Held::Number);
    assert!(slider.capabilities().set_value && !slider.capabilities().press);
    let read_only = facts(51, SHOWN | bit(43), &["Value"]);
    assert!(!read_only.capabilities().set_value);
    // A bar that shows progress has a number and nothing sets it.
    for bar in [42, 103] {
        let bar = facts(bar, SHOWN, &["Component", "Value"]);
        assert_eq!(bar.held(), Held::Number);
        assert!(!bar.capabilities().set_value);
    }
    // What LibreOffice's writer says of a toolbar's button, item and line
    // and of its menu: a Value that is no number of theirs.
    for item in [43, 62, 39, 50, 33] {
        let item = facts(item, SHOWN, &["Action", "Component", "Value"]);
        assert_eq!(item.held(), Held::Nothing);
        assert!(!item.capabilities().set_value);
    }

    let secret = facts(40, ENTRY, &edits);
    assert_eq!(secret.held(), Held::Nothing);
    assert!(secret.password() && secret.state().password);
    let inside = Facts {
        inside_password: true,
        ..entry
    };
    assert_eq!(inside.held(), Held::Nothing);
    assert!(inside.state().password);
}

#[test]
fn bounds_are_the_place_of_what_is_shown() {
    let frame = Facts {
        extents: Some((0, 0, 1366, 741)),
        ..facts(23, FRAME, &["Component"])
    };
    let whole = Bounds {
        x: 0,
        y: 0,
        width: 1366,
        height: 741,
    };
    assert_eq!(frame.bounds(), Some(whole));
    assert!(frame.state().enabled && frame.capabilities() == NONE);
    // On a page that is not shown GTK gives this place, and no `showing`.
    let off_page = Facts {
        extents: Some((i32::MIN, i32::MIN, 1, 1)),
        ..facts(44, OFF_PAGE, &["Component"])
    };
    assert_eq!(off_page.bounds(), None);
    let hidden = |states| facts(43, states, &[]).bounds();
    assert_eq!(hidden(SHOWN & !bit(25)), None);
    assert_eq!(hidden(SHOWN & !bit(30)), None);
    assert!(hidden(SHOWN).is_some());
    let unplaced = Facts {
        extents: None,
        ..facts(43, SHOWN, &[])
    };
    assert_eq!(unplaced.bounds(), None);

    let corner = rectangle((-5, -7, 10, 20)).map(|b| (b.x, b.y));
    assert_eq!(corner, Some((-5, -7)));
    for empty in [(0, 0, 0, 20), (0, 0, 10, 0), (0, 0, -1, 20), (0, 0, 10, -1)] {
        assert_eq!(rectangle(empty), None, "{empty:?}");
    }
}

#[test]
fn an_action_is_picked_by_its_name_and_by_what_its_element_is() {
    let actions =
        |role, states, names: &[&str]| naming(facts(role, states, &["Action", "Component"]), names);
    // A click is a press; Enter (`activate`) is not a click, and an entry's
    // is the one it has. GTK 3's `press` of a combo box opens a list with a
    // grab of the mouse and keyboard, so it is no press here.
    assert_eq!(actions(43, SHOWN, &["click"]).press_action(), Some(0));
    assert_eq!(actions(11, SHOWN, &["press"]).press_action(), None);
    assert!(!actions(11, SHOWN, &["press"]).capabilities().press);
    assert_eq!(actions(33, SHOWN, &["click"]).press_action(), None);
    let popup = actions(43, SHOWN | 1 << 42, &["click"]);
    assert!(!popup.capabilities().press);
    let entry = actions(61, ENTRY, &["activate"]);
    assert_eq!(entry.press_action(), None);
    assert!(!entry.capabilities().press);

    // A switch has `toggle`. A box, a toggle button and a check menu item
    // are flipped by `click`; a button that only clicks, and
    // an element that is checked by its state alone, are not.
    assert_eq!(actions(130, SHOWN, &["toggle"]).toggle_action(), Some(0));
    for role in [7, 8, 62] {
        let flips = actions(role, SHOWN, &["edit", "click"]).toggle_action();
        assert_eq!(flips, Some(1), "{role}");
    }
    // A radio button is chosen and never unchosen: `click` presses it, and
    // flips nothing (a `toggle` on one reported done and changed nothing).
    for role in [44, 45] {
        let radio = actions(role, SHOWN, &["click"]);
        assert_eq!(radio.toggle_action(), None, "{role}");
        let can = radio.capabilities();
        assert!(can.press && !can.toggle, "{role}");
        assert_eq!(radio.state().checked, Some(false), "{role}");
    }
    assert_eq!(actions(43, SHOWN, &["click"]).toggle_action(), None);
    let by_state = actions(56, SHOWN | bit(41), &["click", "activate"]);
    assert_eq!(by_state.toggle_action(), None);
    assert_eq!(
        actions(56, SHOWN | bit(41), &["toggle"]).toggle_action(),
        Some(0)
    );

    // An expander is a toggle button that can be expanded, and flips by
    // `activate`, as a tree row does by `expand or contract`; an element
    // that is not expandable, or has neither, does not fold.
    let expander = actions(62, SHOWN | bit(9), &["activate"]);
    assert_eq!(
        (expander.fold_action(), expander.toggle_action()),
        (Some(0), Some(0))
    );
    let row = actions(
        56,
        SHOWN | bit(9),
        &["expand or contract", "edit", "activate"],
    );
    assert_eq!(row.fold_action(), Some(0));
    assert_eq!(actions(62, SHOWN, &["activate"]).fold_action(), None);
    assert_eq!(
        actions(56, SHOWN | bit(9), &["activate"]).fold_action(),
        None
    );
}

#[test]
fn focus_needs_the_component_interface_and_a_row_is_selected_by_its_parent() {
    let mut row = facts(32, SHOWN | bit(22), &["Component"]);
    assert!(row.capabilities().focus && !row.capabilities().select);
    row.parent_selects = true;
    assert!(row.capabilities().select && row.capabilities().press);
    assert!(!facts(32, SHOWN, &[]).capabilities().focus);
    assert!(facts(23, FRAME, &[]).active() && !facts(23, SHOWN, &[]).active());
}
