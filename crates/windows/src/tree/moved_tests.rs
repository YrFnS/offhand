//! Tests for `moved`: rows are pairs of the name in the tree and what the
//! app answered for the place, its name then and its columns.

use super::moved::{Asked, whose};

type Answer = Option<(&'static str, &'static str)>;

fn of(rows: &[(u8, &str, Answer)]) -> Vec<Option<&'static str>> {
    let asked = |(list, name, answer): &(u8, &str, Answer)| Asked {
        list: *list,
        name: (*name).to_owned(),
        answer: answer.map(|(name, held)| (name.to_owned(), held)),
    };
    whose(&rows.iter().map(asked).collect::<Vec<_>>())
}

#[test]
fn in_a_list_at_rest_each_row_has_its_own_answer() {
    let rows = [
        (0, "a", Some(("a", "1"))),
        (0, "twin", Some(("twin", "2"))),
        (0, "twin", Some(("twin", "3"))),
        // Not reached in time.
        (0, "d", None),
    ];
    assert_eq!(of(&rows), [Some("1"), Some("2"), Some("3"), None]);
}

#[test]
fn one_more_row_on_top_leaves_one_row_without_its_columns() {
    let rows = [
        (0, "a", Some(("new", "0"))),
        (0, "b", Some(("a", "1"))),
        (0, "c", Some(("b", "2"))),
    ];
    assert_eq!(of(&rows), [Some("1"), Some("2"), None]);
}

#[test]
fn a_row_that_answered_at_two_places_is_told_once_it_says_the_same() {
    // The new row came after the first answer.
    let rows = [(0, "a", Some(("a", "1"))), (0, "b", Some(("a", "1")))];
    assert_eq!(of(&rows), [Some("1"), None]);
    let rows = [(0, "a", Some(("a", "1"))), (0, "b", Some(("a", "2")))];
    assert_eq!(of(&rows), [None, None]);
}

#[test]
fn rows_of_one_name_are_not_told_once_their_list_moved() {
    let rows = [
        (0, "twin", Some(("b", "2"))),
        (0, "b", Some(("twin", "1"))),
        (0, "twin", Some(("twin", "3"))),
        // Another list of the same window is at rest.
        (1, "twin", Some(("twin", "4"))),
        (1, "twin", Some(("twin", "5"))),
    ];
    assert_eq!(of(&rows), [None, Some("2"), None, Some("4"), Some("5")]);
}
