//! `select` makes the element the only selected one of its list: a list of
//! multiple mode adds a row that `SelectChild` is given, so the others are
//! cleared first. Against an app that keeps the list as GTK 3 does (see
//! `Group`): the numbers of its selected children, and what it answers.

use std::sync::{Arc, Mutex};

use offhand_core::error::ErrorCode;
use offhand_core::platform::ElementAction;

/// The list `/row` and `/picked` are in, which the app keeps.
pub(crate) struct Group {
    /// The numbers of its selected children.
    pub(crate) selected: Mutex<Vec<i32>>,
    /// `SelectChild` adds to the selection, as in a list of multiple mode.
    pub(crate) multiple: bool,
    /// `ClearSelection` empties it. A group that is never empty, as a
    /// notebook's tabs are, answers false and keeps its selection.
    pub(crate) clears: bool,
    /// `SelectChild` is done.
    pub(crate) selects: bool,
}

impl Group {
    /// The group in `shared`, which nothing else holds, as a value to change.
    pub(crate) fn take(shared: Arc<Self>) -> Self {
        Arc::into_inner(shared).expect("nobody else holds it")
    }

    pub(crate) fn of(selected: &[i32], multiple: bool) -> Arc<Self> {
        Arc::new(Self {
            selected: Mutex::new(selected.to_vec()),
            multiple,
            clears: true,
            selects: true,
        })
    }
}

use crate::act_tests::{acting_in, did, run, things};

const SELECT: ElementAction = ElementAction::Select;

fn selected(group: &Group) -> Vec<i32> {
    group.selected.lock().expect("the group").clone()
}

#[test]
fn a_row_becomes_the_only_selected_one_in_a_list_of_either_mode() {
    for multiple in [true, false] {
        let group = Group::of(&[1, 2], multiple);
        let (fake, done) = acting_in("only", things(), Some(true), group.clone());
        run(&fake, "/row", &SELECT).expect("the row is selected");
        assert_eq!(selected(&group), [3], "multiple: {multiple}");
        assert_eq!(
            did(&done),
            ["ClearSelection /list ", "SelectChild /list 3"],
            "multiple: {multiple}"
        );
    }
}

#[test]
fn the_only_selected_row_costs_no_call_and_one_of_several_is_made_the_only_one() {
    let group = Group::of(&[3], true);
    let (fake, done) = acting_in("alone", things(), Some(true), group.clone());
    run(&fake, "/picked", &SELECT).expect("it is the only one");
    assert!(did(&done).is_empty());

    let group = Group::of(&[1, 3], true);
    let (fake, done) = acting_in("two", things(), Some(true), group.clone());
    run(&fake, "/picked", &SELECT).expect("it is made the only one");
    assert_eq!(selected(&group), [3]);
    assert_eq!(did(&done).len(), 2);
}

#[test]
fn a_group_that_is_never_empty_is_selected_by_replacing() {
    // A notebook's tabs: ClearSelection answers false, and SelectChild
    // replaces what was selected.
    let group = Arc::new(Group {
        clears: false,
        ..Group::take(Group::of(&[1], false))
    });
    let (fake, _) = acting_in("tabs", things(), Some(true), group.clone());
    run(&fake, "/row", &SELECT).expect("the tab is selected");
    assert_eq!(selected(&group), [3]);
}

#[test]
fn others_that_stay_selected_and_a_second_call_that_fails_are_said() {
    // Multiple, and it cannot be cleared: the row is added to the others.
    let group = Arc::new(Group {
        clears: false,
        ..Group::take(Group::of(&[1], true))
    });
    let (fake, _) = acting_in("stuck", things(), Some(true), group);
    let failed = run(&fake, "/row", &SELECT).expect_err("two stay selected");
    assert_eq!(failed.code, ErrorCode::Unsupported);
    assert!(
        failed.message.contains("others stay selected"),
        "{}",
        failed.message
    );

    // Cleared, and the app then does not select: the group is left empty,
    // and the error says so.
    let group = Arc::new(Group {
        selects: false,
        ..Group::take(Group::of(&[1, 2], true))
    });
    let (fake, _) = acting_in("half", things(), Some(true), group.clone());
    let failed = run(&fake, "/row", &SELECT).expect_err("the app did not select");
    assert!(failed.message.contains("deselected"), "{}", failed.message);
    assert!(selected(&group).is_empty());
}
