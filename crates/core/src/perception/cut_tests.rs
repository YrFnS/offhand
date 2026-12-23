//! What a snapshot prints of a long name or value, and that a row of a list
//! says no less in one line than its columns did in several.

use super::cut::{BETWEEN_COLUMNS, Most};
use super::*;
use crate::config::Limits;
use crate::platform::{ElementHandle, RawElement};

/// A row called "Spooler" that holds `columns`.
fn row(columns: &[&str]) -> RawElement {
    let mut row = RawElement::new(ElementHandle(2), Role::ListItem, "Spooler");
    row.value = Some(columns.join(BETWEEN_COLUMNS));
    row.capabilities.select = true;
    row
}

/// The value a snapshot prints of `element`, in both forms.
fn printed(element: RawElement) -> String {
    let snapshot = Snapshot::from_tree(element);
    let view = snapshot.view(&Filter::default(), &Limits::default());
    let view = view.expect("no subtree is named");
    let value = view.to_json()["elements"][0]["value"]
        .as_str()
        .expect("it has a value")
        .to_owned();
    let text = view.to_text();
    assert!(text.contains(&format!("=\"{value}\"")), "{text}");
    value
}

#[test]
fn a_row_says_what_stands_after_a_long_column() {
    // Longer than a value's 80 characters, and shorter than a text's 300.
    let about = "a".repeat(200);
    let columns = [&*about, "Running", "Manual"];
    assert_eq!(printed(row(&columns)), columns.join(" | "));
    // Longer than all a row may take: the long column alone is cut.
    let about = "a".repeat(5000);
    let value = printed(row(&["x", &about, "Running", "Manual"]));
    assert!(value.starts_with("x | aaa"), "{value}");
    assert!(value.ends_with("a… | Running | Manual"), "{value}");
    assert_eq!(value.chars().count(), 300);
    // Two long ones share what there is.
    let value = printed(row(&[&about, "Running", &about]));
    let lengths: Vec<usize> = value.split(" | ").map(|c| c.chars().count()).collect();
    assert_eq!(lengths, [143, 7, 143]);
}

#[test]
fn no_row_is_longer_than_a_text_may_be_however_many_columns_it_has() {
    for (column, times) in [("", 100_000), ("a", 100_000), ("ab", 90), ("é", 5000)] {
        let value = printed(row(&vec![column; times]));
        let length = value.chars().count();
        assert!((250..=301).contains(&length), "{column:?}: {length}");
    }
}

#[test]
fn a_value_that_can_be_set_and_one_of_no_row_keep_the_shorter_limit() {
    let long = "a | ".repeat(100);
    let cut = format!("{}…", &long[..80]);
    let mut field = row(&[&long]);
    field.capabilities.set_value = true;
    assert_eq!(printed(field), cut);
    let mut other = row(&[&long]);
    other.role = Role::Slider;
    assert_eq!(printed(other), cut);
}

#[test]
fn whole_cuts_nothing() {
    let long = "a | ".repeat(1000);
    let snapshot = Snapshot::from_tree(row(&[&long]));
    let element = &snapshot.elements()[0];
    assert_eq!(Most::WHOLE.value(element).as_deref(), Some(&*long));
}
