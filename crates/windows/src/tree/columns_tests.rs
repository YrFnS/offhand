//! Tests for `columns`, over the rows of System Information on Windows 11.
//! `single_tests` and `tests/own_tree.rs` hold the module against live lists.

use std::cell::Cell;
use std::time::Duration;

use windows::Win32::UI::Accessibility::{UIA_ControlTypePropertyId, UIA_TextControlTypeId};
use windows::Win32::UI::WindowsAndMessaging::{WS_CHILD, WS_POPUP, WS_VISIBLE};
use windows::core::w;

use super::TreeReader;
use super::columns::{beside, joined, leave_out, shown_first};
use super::held::{Held, Holdings, fill};
use super::held_tests::{Field, made, made_of, one_reader};
use crate::cache;
use crate::classic::Column;
use crate::com::ComApartment;

/// The app's columns `order`, from left to right, of which `hidden` are.
fn shown(order: &[usize], hidden: &[usize]) -> Vec<Column> {
    let column = |index: &usize| Column {
        first: *index == 0,
        hidden: hidden.contains(index),
    };
    order.iter().map(column).collect()
}

fn of(name: &str, texts: &[&str], columns: &[Column]) -> String {
    let texts = texts.iter().map(|text| (*text).to_owned()).collect();
    joined(name, texts, columns)
}

/// `of` for a list whose columns are as its app made them.
fn plain(name: &str, texts: &[&str]) -> String {
    let order: Vec<usize> = (0..texts.len()).collect();
    of(name, texts, &shown(&order, &[]))
}

#[test]
fn a_row_holds_the_columns_after_its_name() {
    let row = plain("System Type", &["System Type", "x64-based PC"]);
    assert_eq!(row, "x64-based PC");
    let service = ["AppInfo", "Application Information", "Running", "Manual"];
    let row = plain("AppInfo", &service);
    assert_eq!(row, "Application Information | Running | Manual");
}

#[test]
fn an_empty_column_keeps_the_others_in_place() {
    assert_eq!(plain("a", &["a", "", "c", "", ""]), " | c");
    // A row with no more than its name holds nothing.
    assert_eq!(plain("a", &["a"]), "");
    assert_eq!(plain("a", &["a", "", ""]), "");
}

#[test]
fn a_first_column_that_is_not_the_name_is_told() {
    assert_eq!(plain("", &["one", "two"]), "one | two");
}

#[test]
fn a_hidden_column_is_not_told() {
    let columns = shown(&[0, 1, 2, 3], &[1, 3]);
    assert_eq!(of("a", &["a", "unseen", "c", "unseen"], &columns), "c");
    // One that is empty and in sight keeps its place, a hidden one has none.
    assert_eq!(
        of("a", &["a", "unseen", "", "d"], &shown(&[0, 1, 2, 3], &[1])),
        " | d"
    );
}

#[test]
fn reordered_columns_are_told_as_they_stand_on_screen() {
    // The name was dragged to third place, and the size reads the same.
    let columns = shown(&[3, 2, 0, 1], &[1]);
    assert_eq!(of("7", &["Text", "7", "7", "unseen"], &columns), "Text | 7");
    assert_eq!(of("7", &["7", "", "7", "unseen"], &columns), "7");
}

#[test]
fn a_list_that_does_not_say_its_columns_has_them_all_told() {
    assert_eq!(of("a", &["c", "a", "b"], &[]), "c | b");
    let other = shown(&[0, 1], &[1]);
    assert_eq!(of("a", &["a", "b", "c"], &other), "b | c");
}

#[test]
fn the_rows_on_screen_are_read_first_and_the_last_ones_only_in_time() {
    // The rows 3 and 4 are on screen, and there is time for three of six.
    let rows = || (0..6).map(|row| ((3..5).contains(&row), row)).collect();
    let asked = Cell::new(0);
    let read = |row: &i32| {
        asked.set(asked.get() + 1);
        (*row != 4).then_some(())
    };
    let told = shown_first(rows(), || asked.get() < 3, read);
    // Row 4 was gone when it was asked.
    let wanted = [
        (3, Some(())),
        (4, None),
        (0, Some(())),
        (1, None),
        (2, None),
        (5, None),
    ];
    assert_eq!(told, wanted);
    assert_eq!(asked.get(), 3, "no row is asked once the time is over");
}

#[test]
fn the_description_of_a_row_with_a_password_in_it_is_not_told() {
    let held = || Held {
        value: None,
        described: Some("Kind: Text, Secret: Apples12".to_owned()),
    };
    assert_eq!(beside(held(), true).described, None);
    assert_eq!(beside(held(), false), held());
}

/// A closed list of Windows Forms had no value in a snapshot and one when it
/// was read again, so a batch that did nothing had changed the window.
#[test]
fn what_the_request_for_all_says_nothing_of_is_asked_alone() {
    let held = |value: &str| Held {
        value: Some(value.to_owned()),
        described: None,
    };
    let said = || Holdings::from([(vec![1], held("Sam"))]);
    let asked = || vec![(vec![1], "field"), (vec![2], "list"), (vec![3], "gone")];
    let alone = |name: &&str| {
        assert_ne!(*name, "field", "it was read");
        Ok((*name == "list").then(|| held("Pears")))
    };
    let all = fill(said(), asked(), || true, alone).expect("all is read");
    let both = [(vec![1], held("Sam")), (vec![2], held("Pears"))];
    assert_eq!(all, Holdings::from(both));
    // With no time left what is known stands.
    let late = fill(said(), asked(), || false, alone).expect("nothing is read");
    assert_eq!(late, said());
}

/// What was joined to an element without a runtime id goes by its place in
/// the tree (`joined`), and a row's columns are left out before what is
/// below it is listed.
#[test]
fn what_is_left_of_a_row_keeps_its_place_in_the_tree() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    // A text, a field and a text: the texts are told as the row's columns.
    let window = Field(made(w!("made-up"), WS_POPUP | WS_VISIBLE, None));
    let part = |class| made_of(class, w!("part"), WS_CHILD | WS_VISIBLE, Some(window.0));
    let _parts = [part(w!("STATIC")), part(w!("EDIT")), part(w!("STATIC"))];
    // SAFETY: the reader's objects are live, and the window is there.
    let tree = unsafe {
        let element = reader.automation.ElementFromHandle(window.0);
        let element = element.expect("the window is an element");
        element.BuildUpdatedCache(&reader.tree_request)
    };
    let mut below = cache::children(&tree.expect("it is read")).expect("it has parts");
    let is_text =
        |part| cache::number(part, UIA_ControlTypePropertyId) == Ok(UIA_TextControlTypeId.0);
    let texts: Vec<bool> = below.iter().map(is_text).collect();
    assert_eq!(texts, [true, false, true]);
    let mut places: Vec<usize> = (0..below.len()).collect();
    leave_out(&mut below, &mut places).expect("the cache says what each is");
    assert_eq!((below.len(), places), (1, vec![1]));
}
