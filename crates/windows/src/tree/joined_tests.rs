//! Tests for `joined`, over a table as Windows Forms on a .NET Framework
//! before 4.8 lists one: a row and its cells have no runtime id, and the
//! answer for what they hold lists each row right below the window.

use std::time::Duration;

use windows::Win32::UI::Accessibility::UIA_DataItemControlTypeId;
use windows::Win32::UI::WindowsAndMessaging::{
    ES_PASSWORD, WINDOW_STYLE, WS_CHILD, WS_POPUP, WS_VISIBLE,
};
use windows::core::w;

use super::held::{Held, Holdings};
use super::held_tests::{Field, made, one_reader};
use super::joined::{Joined, Part, by_id, join, part};
use super::{TreeReader, properties};
use crate::com::ComApartment;

/// An element of the tree with the runtime id `id`, or with none, and
/// whether the answer lists it.
fn of_tree(id: Option<i32>, name: &str, listed: bool, below: Vec<Part>) -> Part {
    Part {
        id: id.map(|id| vec![id]),
        kind: (UIA_DataItemControlTypeId.0, name.to_owned(), false, false),
        listed,
        below,
        ..Part::default()
    }
}

/// An element of the answer, which holds `text`.
fn of_values(id: Option<i32>, name: &str, text: &str, below: Vec<Part>) -> Part {
    let held = Held {
        value: None,
        described: Some(text.to_owned()),
    };
    Part {
        held,
        ..of_tree(id, name, true, below)
    }
}

/// A password field of the tree, which the answer never lists.
fn password(below: Vec<Part>) -> Part {
    Part {
        password: true,
        ..of_tree(Some(9), "Password", false, below)
    }
}

/// What was joined to each element, the tree's first and then those below
/// it in their order.
fn texts(joined: &Joined) -> Vec<Option<&str>> {
    let own = joined
        .held
        .as_ref()
        .and_then(|held| held.described.as_deref());
    let below = joined.below.iter().flat_map(texts);
    [own].into_iter().chain(below).collect()
}

/// A window with a button and a table of two rows of two cells.
fn window(rows: Vec<Part>) -> Part {
    let button = of_tree(Some(2), "Count", false, Vec::new());
    let table = of_tree(Some(3), "", false, rows);
    of_tree(Some(1), "stand-in", false, vec![button, table])
}

fn row(number: usize) -> Part {
    let cell = |column: &str| of_tree(None, &format!("{column} Row {number}"), true, Vec::new());
    let cells = vec![cell("City"), cell("Note")];
    of_tree(None, &format!("Row {number}"), true, cells)
}

/// What the answer has for the row `number`, which holds `city` and `note`.
fn answered(number: usize, city: &str, note: &str) -> Part {
    let cell =
        |column: &str, text| of_values(None, &format!("{column} Row {number}"), text, Vec::new());
    let cells = vec![cell("City", city), cell("Note", note)];
    of_values(
        None,
        &format!("Row {number}"),
        &format!("{city};{note}"),
        cells,
    )
}

fn answer(rows: Vec<Part>) -> Part {
    of_values(Some(1), "stand-in", "", rows)
}

#[test]
fn an_element_without_an_id_holds_what_the_answer_has_at_its_place() {
    let tree = window(vec![row(0), row(1)]);
    let values = answer(vec![
        answered(0, "Basra", "old"),
        answered(1, "Mosul", "new"),
    ]);
    // The window, the button and the table have an id, and are joined by it.
    let rows = [Some("Basra;old"), Some("Basra"), Some("old")];
    let more = [Some("Mosul;new"), Some("Mosul"), Some("new")];
    let all: Vec<_> = [None; 3].into_iter().chain(rows).chain(more).collect();
    assert_eq!(texts(&join(&tree, &values)), all);
    // The places are those of the tree, for whoever walks it again.
    let joined = join(&tree, &values);
    let note = joined.at(1).at(1).at(1);
    assert_eq!(texts(note), [Some("new")]);
    assert_eq!(texts(joined.at(1).at(7)), [None]);
    // One with an id among them is joined by its id, and counts at its place.
    let field = |held: &str| of_values(Some(4), "Name", held, Vec::new());
    let tree = window(vec![row(0), of_tree(Some(4), "Name", true, Vec::new())]);
    let values = answer(vec![answered(0, "Basra", "old"), field("Layla")]);
    let rows = [Some("Basra;old"), Some("Basra"), Some("old"), None];
    let all: Vec<_> = [None; 3].into_iter().chain(rows).collect();
    assert_eq!(texts(&join(&tree, &values)), all);
}

#[test]
fn a_list_that_changed_between_the_two_requests_gets_no_text_of_another_element() {
    let tree = window(vec![row(0), row(1)]);
    let nothing = vec![None; 9];
    // A row came on top after the tree was read: by its place alone the
    // first row of the tree would hold "Kut".
    let longer = vec![
        answered(7, "Kut", "came"),
        answered(0, "Basra", "old"),
        answered(1, "Mosul", "new"),
    ];
    assert_eq!(texts(&join(&tree, &answer(longer))), nothing);
    // One came and one went: the lists are as long, and the names differ.
    let shifted = vec![answered(7, "Kut", "came"), answered(0, "Basra", "old")];
    assert_eq!(texts(&join(&tree, &answer(shifted))), nothing);
    // One went.
    let shorter = vec![answered(1, "Mosul", "new")];
    assert_eq!(texts(&join(&tree, &answer(shorter))), nothing);
    // Another window answered.
    let other = of_values(Some(5), "stand-in", "", vec![answered(0, "Basra", "old")]);
    assert_eq!(texts(&join(&tree, &other)), nothing);
    // A cell that came into the second row leaves that row's cells alone,
    // and what is beside the row keeps what is certain.
    let mut second = answered(1, "Mosul", "new");
    second
        .below
        .insert(0, of_values(None, "Kind Row 1", "came", Vec::new()));
    let values = answer(vec![answered(0, "Basra", "old"), second]);
    let rows = [Some("Basra;old"), Some("Basra"), Some("old")];
    let more = [Some("Mosul;new"), None, None];
    let all: Vec<_> = [None; 3].into_iter().chain(rows).chain(more).collect();
    assert_eq!(texts(&join(&tree, &values)), all);
}

#[test]
fn an_element_with_another_pattern_or_type_is_another_element() {
    let tree = window(vec![row(0)]);
    for change in 0..3 {
        let mut values = answer(vec![answered(0, "Basra", "old")]);
        let kind = &mut values.below[0].below[1].kind;
        match change {
            0 => kind.0 += 1,
            1 => kind.2 = true,
            _ => kind.3 = true,
        }
        let rows = [Some("Basra;old"), None, None];
        let all: Vec<_> = [None; 3].into_iter().chain(rows).collect();
        assert_eq!(texts(&join(&tree, &values)), all);
    }
}

#[test]
fn nothing_is_joined_beside_a_password_field() {
    // A field went, and something of its name came to be inside the
    // password field: the answer lists that where the field was.
    let field = of_tree(None, "Code", true, Vec::new());
    let tree = of_tree(
        Some(1),
        "stand-in",
        false,
        vec![field, password(Vec::new())],
    );
    let inside = of_values(None, "Code", "hunter2", Vec::new());
    assert_eq!(texts(&join(&tree, &answer(vec![inside]))), [None; 3]);
    // So it is with the field still there, and with what the tree itself
    // lists inside a password field.
    let said = of_values(None, "Code", "1234", Vec::new());
    assert_eq!(texts(&join(&tree, &answer(vec![said.clone()]))), [None; 3]);
    let inside = password(vec![of_tree(None, "Code", true, Vec::new())]);
    let tree = of_tree(Some(1), "stand-in", false, vec![inside]);
    assert_eq!(texts(&join(&tree, &answer(vec![said]))), [None; 3]);
    // A password field below another element that the answer lists stops
    // what is beside it there, and nothing else.
    let group = |below| of_tree(Some(6), "Sign in", true, below);
    let field = of_tree(None, "Code", true, Vec::new());
    let tree = window(vec![group(vec![field, password(Vec::new())]), row(0)]);
    let code = of_values(None, "Code", "1234", Vec::new());
    let group = of_values(Some(6), "Sign in", "", vec![code]);
    let values = answer(vec![group, answered(0, "Basra", "old")]);
    let rows = [Some("Basra;old"), Some("Basra"), Some("old")];
    let all: Vec<_> = [None; 6].into_iter().chain(rows).collect();
    assert_eq!(texts(&join(&tree, &values)), all);
}

#[test]
fn what_was_joined_is_kept_without_a_request_and_never_inside_a_password_field() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    let field = Field::new(0);
    // SAFETY: the reader's objects are live, and the window is there.
    let tree = unsafe {
        let window = reader.automation.ElementFromHandle(field.0);
        let window = window.expect("the field is an element");
        window.BuildUpdatedCache(&reader.tree_request)
    };
    let tree = tree.expect("the field is read");
    let joined = Held {
        value: Some("joined".to_owned()),
        described: None,
    };
    let ask = reader.without_id();
    let mut properties = properties(&tree).expect("the tree says what it is");
    // Asked, the field would say "made-up".
    let held = ask(&tree, &properties, Some(&joined));
    assert_eq!(held, Some(Some(joined.clone())));
    properties.password = true;
    assert_eq!(ask(&tree, &properties, Some(&joined)), Some(None));
}

#[test]
fn the_tree_says_which_elements_the_answer_lists() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    // A window with a text field beside a password field.
    let window = Field(made(w!("made-up"), WS_POPUP | WS_VISIBLE, None));
    let child = |text, style: i32| {
        let style = WINDOW_STYLE(style as u32) | WS_CHILD | WS_VISIBLE;
        made(text, style, Some(window.0))
    };
    let (_beside, _secret) = (child(w!("beside"), 0), child(w!("secret"), ES_PASSWORD));
    // SAFETY: the reader's objects are live, and the window is there.
    let (tree, values) = unsafe {
        let element = reader.automation.ElementFromHandle(window.0);
        let element = element.expect("the window is an element");
        let tree = element.BuildUpdatedCache(&reader.tree_request);
        let values = element.BuildUpdatedCache(&reader.holdings_request);
        (tree.expect("it is read"), values.expect("it answers"))
    };
    let tree = part(&tree, false).expect("the tree is read from its cache");
    let values = part(&values, true).expect("the answer is read from its cache");
    let (in_tree, in_answer) = (listed(&tree), listed(&values));
    assert_eq!(in_tree, in_answer);
    assert!(!in_tree.is_empty() && in_tree.iter().all(Option::is_some));
    assert!(has_password(&tree));
    // Every element of it has an id, so nothing is to be joined by a place.
    assert!(!by_id(&values, &mut Holdings::new()));
}

/// The runtime ids of the elements below `part` that the answer lists.
fn listed(part: &Part) -> Vec<Option<Vec<i32>>> {
    let own = |below: &Part| below.listed.then(|| below.id.clone());
    let all = |below| own(below).into_iter().chain(listed(below));
    part.below.iter().flat_map(all).collect()
}

fn has_password(part: &Part) -> bool {
    part.password || part.below.iter().any(has_password)
}
