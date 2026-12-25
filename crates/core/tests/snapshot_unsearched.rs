//! What a search says that it did not look through: the rows a list has no
//! element for, and the rest of a long text. A snapshot that is no search
//! marks them and says no more.

use offhand_core::config::Limits;
use offhand_core::perception::{Filter, Role, Snapshot};
use offhand_core::platform::{ElementHandle, RawElement};
use serde_json::{Value, json};

/// A window with a list that loaded two of its rows, a table that chooses no
/// row by its name, a button and a text of which only the start was read.
fn window(unread: bool) -> Snapshot {
    let named = |id, role, name: &str| RawElement::new(ElementHandle(id), role, name);
    let mut list = named(2, Role::List, "Files");
    list.children = vec![
        named(3, Role::ListItem, "Row 1"),
        named(4, Role::ListItem, "Row 2"),
    ];
    list.state.rows_unread = unread;
    (list.capabilities.set_value, list.capabilities.chosen) = (true, true);
    let mut table = named(5, Role::Other, "");
    table.state.rows_unread = unread;
    table.children = vec![named(6, Role::ListItem, "Order 1")];
    let save = named(7, Role::Button, "Save");
    let mut log = named(8, Role::TextField, "Log");
    log.value = Some("Row upon row".to_owned());
    log.state.text_unread = unread;
    let mut root = named(1, Role::Window, "Shop");
    root.children = vec![list, table, save, log];
    Snapshot::from_tree(root)
}

/// The notes `filter` ends the text form with, after `listed` elements, and
/// the two keys of the JSON form.
fn notes(snapshot: &Snapshot, filter: &Filter, listed: usize) -> (String, Value, Value) {
    let view = snapshot.view(filter, &Limits::default());
    let view = view.expect("the filter names no id it lacks");
    assert_eq!(view.elements().len(), listed);
    let text: Vec<String> = view.to_text().lines().map(str::to_owned).collect();
    let json = view.to_json();
    let key = |key: &str| json.get(key).cloned().unwrap_or_default();
    (
        text[listed..].join("\n"),
        key("rows_unread"),
        key("text_unread"),
    )
}

fn text(text: &str) -> Filter {
    Filter {
        text: Some(text.to_owned()),
        ..Filter::default()
    }
}

const ROWS: &str = "rows not searched, as the app has not loaded them, in #2 list \"Files\", #5 \
                    other: `scroll` the list and search again, or choose one by its exact name, \
                    as `set #2 \"name\"`";
const TEXT: &str = "text not searched, as no more than its start was read, in #8 field \"Log\": \
                    read it by within and from 0";

#[test]
fn a_search_by_text_names_what_it_did_not_look_through() {
    let both = format!("{ROWS}\n{TEXT}");
    // Where it finds nothing, and where it finds some.
    for (wanted, found) in [("Row 400", 0), ("Row 1", 1)] {
        let (said, rows, texts) = notes(&window(true), &text(wanted), found);
        assert_eq!(said, both, "{wanted}");
        assert_eq!((rows, texts), (json!([2, 5]), json!([8])));
    }
}

#[test]
fn a_search_by_role_or_within_an_element_names_the_lists_it_reaches() {
    let window = window(true);
    let by_role = Filter {
        role: Some(Role::ListItem),
        ..Filter::default()
    };
    let (said, rows, texts) = notes(&window, &by_role, 3);
    assert_eq!(
        (said.as_str(), rows, texts),
        (ROWS, json!([2, 5]), Value::Null)
    );

    let within = |id| Filter {
        subtree: Some(id),
        ..Filter::default()
    };
    let (said, rows, _) = notes(&window, &within(5), 2);
    let table = "rows not searched, as the app has not loaded them, in #5 other: `scroll` #5 and \
                 search again";
    assert_eq!((said.as_str(), rows), (table, json!([5])));
    let (said, rows, texts) = notes(&window, &within(7), 1);
    assert_eq!((said.as_str(), rows, texts), ("", Value::Null, Value::Null));
}

#[test]
fn what_is_no_search_marks_them_and_says_no_more() {
    let snapshot = window(true);
    let view = snapshot.view(&Filter::default(), &Limits::default());
    let view = view.expect("no subtree is named");
    let lines = "#1 window \"Shop\"\n #2 list \"Files\" rows-unread set\n  #3 listitem \"Row 1\"\n  \
                 #4 listitem \"Row 2\"\n #5 other rows-unread\n  #6 listitem \"Order 1\"\n \
                 #7 button \"Save\"\n #8 field \"Log\"=\"Row upon row\" text-unread\n";
    assert_eq!(view.to_text(), lines);
    let json = view.to_json();
    assert_eq!(json.get("rows_unread"), None);
    assert_eq!(json["elements"][1]["state"]["rows_unread"], true);
    assert_eq!(json["elements"][7]["state"]["text_unread"], true);
    assert_eq!(json["elements"][0]["state"].get("rows_unread"), None);
    assert_eq!(json["elements"][0]["state"].get("text_unread"), None);
}

#[test]
fn a_window_that_was_read_whole_is_searched_without_a_word() {
    for wanted in ["Row 400", "Row 1"] {
        let found = usize::from(wanted == "Row 1");
        let (said, rows, texts) = notes(&window(false), &text(wanted), found);
        assert_eq!((said.as_str(), rows, texts), ("", Value::Null, Value::Null));
    }
}

#[test]
fn of_many_lists_a_few_are_named() {
    let mut root = RawElement::new(ElementHandle(1), Role::Window, "Shop");
    for id in 2..7 {
        let mut list = RawElement::new(ElementHandle(id), Role::List, "Files");
        list.state.rows_unread = true;
        root.children.push(list);
    }
    let (said, rows, _) = notes(&Snapshot::from_tree(root), &text("Row"), 0);
    let start = "rows not searched, as the app has not loaded them, in #2 list \"Files\", #3 list \
                 \"Files\", #4 list \"Files\" and 2 more: ";
    assert!(said.starts_with(start), "{said}");
    assert_eq!(rows, json!([2, 3, 4, 5, 6]));
}
