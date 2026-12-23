//! Tests for `columns`, over the rows of System Information on Windows 11.
//! `single_tests` and `tests/own_tree.rs` hold the module against live lists.

use super::columns::{beside, joined};
use super::held::Held;
use crate::classic::Column;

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
fn the_description_of_a_row_with_a_password_in_it_is_not_told() {
    let held = || Held {
        value: None,
        described: Some("Kind: Text, Secret: Apples12".to_owned()),
    };
    assert_eq!(beside(held(), true).described, None);
    assert_eq!(beside(held(), false), held());
}
