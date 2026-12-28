//! Tests for `joined`, over a table as Windows Forms on a .NET Framework
//! before 4.8 lists one: a row and its cells have no runtime id, each is
//! named by its place whatever row is there, and the answer for what they
//! hold lists each row right below the window.
//!
//! A number stands in for a live element: 10 times the number of its row,
//! and 1 or 2 more for the cell of its first or second column. The row 3
//! holds "City 3;Note 3" and its cells "City 3" and "Note 3".

use std::time::Duration;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::UI::Accessibility::{
    UIA_DataItemControlTypeId, UIA_NativeWindowHandlePropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ES_PASSWORD, WINDOW_STYLE, WS_CHILD, WS_POPUP, WS_VISIBLE,
};
use windows::core::w;

use super::held::{Held, Holdings};
use super::held_tests::{Field, made, one_reader};
use super::joined::{by_id, join, kept, part, unless_alone};
use super::{TreeReader, properties};
use crate::cache;
use crate::com::ComApartment;

type Part = super::joined::Part<u32>;
type Joined = super::joined::Joined<u32>;

fn held(text: &str) -> Held {
    Held {
        value: None,
        described: Some(text.to_owned()),
    }
}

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

/// An element of the answer, which is `live` and holds `text`.
fn of_values(id: Option<i32>, name: &str, (text, live): (&str, u32), below: Vec<Part>) -> Part {
    Part {
        of: Some((held(text), live)),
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

/// The rows of a table that has the rows numbered `order` from its top, as
/// the tree lists them, or as the `answer` does.
fn rows(order: &[u32], answer: bool) -> Vec<Part> {
    let one = |name: String, text: String, live, below| {
        if answer {
            of_values(None, &name, (&text, live), below)
        } else {
            of_tree(None, &name, true, below)
        }
    };
    let row = |(place, &row): (usize, &u32)| {
        let cell = |column: &str, live| {
            let (name, text) = (format!("{column} Row {place}"), format!("{column} {row}"));
            one(name, text, live, Vec::new())
        };
        let cells = vec![cell("City", row * 10 + 1), cell("Note", row * 10 + 2)];
        let text = format!("City {row};Note {row}");
        one(format!("Row {place}"), text, row * 10, cells)
    };
    order.iter().enumerate().map(row).collect()
}

/// The tree of a window with a button and a table of `rows`.
fn window(rows: Vec<Part>) -> Part {
    let button = of_tree(Some(2), "Count", false, Vec::new());
    let table = of_tree(Some(3), "", false, rows);
    of_tree(Some(1), "stand-in", false, vec![button, table])
}

/// The answer for that window.
fn answer(rows: Vec<Part>) -> Part {
    of_values(Some(1), "stand-in", ("", 1), rows)
}

/// What was joined to each element, the tree's first and then those below
/// it in their order: what it holds, and the element.
fn texts(joined: &Joined) -> Vec<Option<(String, u32)>> {
    let text = |(held, live): &(Held, u32)| (held.described.clone().unwrap_or_default(), *live);
    let own = joined.from.as_ref().map(text);
    let below = joined.below.iter().flat_map(texts);
    [own].into_iter().chain(below).collect()
}

/// What is joined to the row `row` and its cells.
fn joined_to(row: u32) -> Vec<Option<(String, u32)>> {
    let joined = join(&window(rows(&[row], false)), &answer(rows(&[row], true)));
    texts(&joined)[3..].to_vec()
}

/// What a read lists of each row and cell of a table that had the rows
/// `then` when its tree was asked for and `now` when what they hold was:
/// the text, and the element under the handle.
fn read(then: &[u32], now: &[u32]) -> Vec<(String, u32)> {
    let joined = join(&window(rows(then, false)), &answer(rows(now, true)));
    let table = Joined::at(Some(&joined), 1);
    // The tree's own elements, and what each says when it is asked alone.
    let own = rows(then, true);
    let one = |own: &Part, joined: Option<&Joined>| {
        let (said, element) = own.of.clone().expect("it is of the answer");
        let (held, live) = kept(
            &element,
            joined.and_then(|joined| joined.from.as_ref()),
            || Some(Some(said)),
        );
        (
            held.flatten()
                .and_then(|held| held.described)
                .unwrap_or_default(),
            live,
        )
    };
    let mut listed = Vec::new();
    for (place, row) in own.iter().enumerate() {
        let joined = Joined::at(table, place);
        listed.push(one(row, joined));
        let cells = row.below.iter().enumerate();
        listed.extend(cells.map(|(at, cell)| one(cell, Joined::at(joined, at))));
    }
    listed
}

/// What the element that the number `live` stands in for holds.
fn text_of(live: u32) -> String {
    let row = live / 10;
    match live % 10 {
        0 => format!("City {row};Note {row}"),
        1 => format!("City {row}"),
        _ => format!("Note {row}"),
    }
}

#[test]
fn an_element_without_an_id_takes_what_the_answer_has_at_its_place() {
    let joined = join(&window(rows(&[1, 2], false)), &answer(rows(&[1, 2], true)));
    // The window, the button and the table have an id, and are joined by it.
    let all = [vec![None; 3], joined_to(1), joined_to(2)].concat();
    assert_eq!(texts(&joined), all);
    assert_eq!(all[3], Some(("City 1;Note 1".to_owned(), 10)));
    assert_eq!(all[8], Some(("Note 2".to_owned(), 22)));
    // The places are those of the tree, for whoever walks it again.
    let table = Joined::at(Some(&joined), 1);
    let note = Joined::at(Joined::at(table, 1), 1);
    assert_eq!(note.map(texts), Some(vec![all[8].clone()]));
    assert_eq!(Joined::at(table, 7), None);
    assert_eq!(Joined::at(None::<&Joined>, 0), None);
    // One with an id among them is joined by its id, and counts at its place.
    let field = of_tree(Some(4), "Name", true, Vec::new());
    let tree = window([rows(&[1], false), vec![field]].concat());
    let field = of_values(Some(4), "Name", ("Layla", 4), Vec::new());
    let values = answer([rows(&[1], true), vec![field]].concat());
    let all = [vec![None; 3], joined_to(1), vec![None]].concat();
    assert_eq!(texts(&join(&tree, &values)), all);
}

#[test]
fn a_table_sorted_between_the_two_requests_is_listed_with_the_handle_of_each_text() {
    // Every name is where it was, so the rule joins: the first row of the
    // tree was the row 1, and the answer has the row 3 at its place.
    let listed = read(&[1, 2, 3], &[3, 2, 1]);
    assert_eq!(listed[0], ("City 3;Note 3".to_owned(), 30));
    assert_eq!(listed[8], ("Note 1".to_owned(), 12));
    // A row came as well, so nothing is joined: each is asked alone.
    let alone = read(&[1, 2, 3], &[4, 3, 2, 1]);
    assert_eq!(alone[0], ("City 1;Note 1".to_owned(), 10));
    for order in [[1, 2, 3], [3, 2, 1], [2, 3, 1]] {
        for (text, live) in read(&[1, 2, 3], &order).into_iter().chain(alone.clone()) {
            assert_eq!(text, text_of(live), "the handle is of another element");
        }
    }
}

#[test]
fn a_list_that_changed_between_the_two_requests_is_not_joined() {
    let tree = window(rows(&[1, 2], false));
    let nothing = vec![None; 9];
    let joined = |rows: &[u32]| texts(&join(&tree, &answer(self::rows(rows, true))));
    // A row came at the end, or on top: every name before it is where it was.
    assert_eq!(joined(&[1, 2, 3]), nothing);
    assert_eq!(joined(&[3, 1, 2]), nothing);
    // One went.
    assert_eq!(joined(&[1]), nothing);
    assert_eq!(joined(&[]), nothing);
    // Another window answered.
    let other = of_values(Some(5), "stand-in", ("", 5), rows(&[1, 2], true));
    assert_eq!(texts(&join(&tree, &other)), nothing);
    // A cell came into the second row: nothing without an id is joined
    // below the one with an id that both are in, and what is in another is.
    let group = |id, below| of_tree(Some(id), "Group", true, below);
    let groups = vec![group(6, rows(&[1, 2], false)), group(7, rows(&[3], false))];
    let tree = window(groups);
    let mut changed = rows(&[1, 2], true);
    let came = of_values(None, "Kind Row 1", ("came", 7), Vec::new());
    changed[1].below.insert(0, came);
    let group = |id, below| of_values(Some(id), "Group", ("", 6), below);
    let values = answer(vec![group(6, changed), group(7, rows(&[3], true))]);
    let all = [vec![None; 11], joined_to(3)].concat();
    assert_eq!(texts(&join(&tree, &values)), all);
}

#[test]
fn an_element_with_another_pattern_or_type_is_another_element() {
    let tree = window(rows(&[1], false));
    for change in 0..3 {
        let mut values = answer(rows(&[1], true));
        let kind = &mut values.below[0].below[1].kind;
        match change {
            0 => kind.0 += 1,
            1 => kind.2 = true,
            _ => kind.3 = true,
        }
        assert_eq!(texts(&join(&tree, &values)), vec![None; 6]);
    }
}

#[test]
fn an_element_that_the_answer_came_to_list_gives_what_it_holds_to_none_below_it() {
    // It is like the one below it, and is at that one's place in the answer.
    let alike = |below| of_tree(None, "", true, below);
    let came = |below| Part {
        listed: false,
        ..alike(below)
    };
    let said = |text, live, below| of_values(None, "", (text, live), below);
    let tree = of_tree(
        Some(1),
        "stand-in",
        false,
        vec![came(vec![alike(Vec::new())])],
    );
    let values = answer(vec![said("above", 7, vec![said("below", 8, Vec::new())])]);
    assert_eq!(texts(&join(&tree, &values)), vec![None; 3]);
    // So it is with more of them below.
    let below = vec![alike(vec![alike(Vec::new())])];
    let tree = of_tree(Some(1), "stand-in", false, vec![came(below)]);
    let last = vec![said("last", 9, Vec::new())];
    let values = answer(vec![said("above", 7, vec![said("below", 8, last)])]);
    assert_eq!(texts(&join(&tree, &values)), vec![None; 4]);
}

#[test]
fn one_that_did_not_say_what_it_holds_is_not_joined_and_fails_no_read() {
    let mut values = answer(rows(&[1], true));
    values.below[0].below[1].of = None;
    let joined = join(&window(rows(&[1], false)), &values);
    let mut all = [vec![None; 3], joined_to(1)].concat();
    all[5] = None;
    assert_eq!(texts(&joined), all);
    // It is asked alone, as each was before there was a join.
    assert_eq!(unless_alone(false, Err(E_FAIL.into())), Ok(None));
    assert_eq!(
        unless_alone(false, Ok(held("said"))),
        Ok(Some(held("said")))
    );
    // One with an id fails the read, as it did.
    assert_eq!(unless_alone(true, Err(E_FAIL.into())), Err(E_FAIL.into()));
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
    let inside = of_values(None, "Code", ("hunter2", 7), Vec::new());
    assert_eq!(texts(&join(&tree, &answer(vec![inside]))), vec![None; 3]);
    // So it is with the field still there, and with what the tree itself
    // lists inside a password field.
    let said = of_values(None, "Code", ("1234", 7), Vec::new());
    assert_eq!(
        texts(&join(&tree, &answer(vec![said.clone()]))),
        vec![None; 3]
    );
    let inside = password(vec![of_tree(None, "Code", true, Vec::new())]);
    let tree = of_tree(Some(1), "stand-in", false, vec![inside]);
    assert_eq!(
        texts(&join(&tree, &answer(vec![said.clone()]))),
        vec![None; 3]
    );
    // A password field below another element that the answer lists stops
    // what is beside it there, and nothing else.
    let group = |below| of_tree(Some(6), "Sign in", true, below);
    let field = of_tree(None, "Code", true, Vec::new());
    let sign_in = group(vec![field, password(Vec::new())]);
    let tree = window([vec![sign_in], rows(&[1], false)].concat());
    let group = of_values(Some(6), "Sign in", ("", 6), vec![said]);
    let values = answer([vec![group], rows(&[1], true)].concat());
    let all = [vec![None; 6], joined_to(1)].concat();
    assert_eq!(texts(&join(&tree, &values)), all);
}

#[test]
fn what_was_joined_is_kept_with_its_element_and_never_inside_a_password_field() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    let field = Field::new(0);
    // SAFETY: the reader's objects are live, and the window is there.
    let (other, tree) = unsafe {
        let window = reader.automation.ElementFromHandle(field.0);
        let window = window.expect("the field is an element");
        let tree = window.BuildUpdatedCache(&reader.tree_request);
        (window, tree.expect("the field is read"))
    };
    // What another element of the answer said, which stands in for it.
    let joined = (held("joined"), other.clone());
    let ask = reader.without_id();
    let mut properties = properties(&tree).expect("the tree says what it is");
    // The text and the element under the handle are of one element.
    let (said, element) = ask(&tree, &properties, Some(&joined));
    assert_eq!((said, &element), (Some(Some(held("joined"))), &other));
    let (said, element) = ask(&tree, &properties, None);
    let said = said.flatten().and_then(|held| held.value);
    assert_eq!((said.as_deref(), &element), (Some("made-up"), &tree));
    properties.password = true;
    let (said, element) = ask(&tree, &properties, Some(&joined));
    assert_eq!((said, &element), (Some(None), &tree));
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
        let values = element.BuildUpdatedCache(&reader.joined_request);
        (tree.expect("it is read"), values.expect("it answers"))
    };
    let tree = part(&tree, false).expect("the tree is read from its cache");
    let values = part(&values, true).expect("the answer is read from its cache");
    let (in_tree, in_answer) = (listed(&tree), listed(&values));
    assert_eq!(in_tree, in_answer);
    assert!(!in_tree.is_empty() && in_tree.iter().all(Option::is_some));
    assert!(has_password(&tree));
    // Every element of it has an id, so nothing is to be joined by a place.
    assert!(!tree.lists_one_without_an_id());
    let mut holdings = Holdings::new();
    by_id(&values, &mut holdings);
    assert_eq!(holdings.len(), in_answer.len() + 1);
    // An element of the answer is read as one of the tree is, if it is kept.
    let (_, beside) = values.below[0].of.as_ref().expect("it says what it holds");
    assert!(properties(beside).is_ok());
    assert!(cache::number(beside, UIA_NativeWindowHandlePropertyId).is_ok_and(|own| own != 0));
}

/// The runtime ids of the elements below `part` that the answer lists.
fn listed(part: &super::joined::Part) -> Vec<Option<Vec<i32>>> {
    let own = |below: &super::joined::Part| below.listed.then(|| below.id.clone());
    let all = |below| own(below).into_iter().chain(listed(below));
    part.below.iter().flat_map(all).collect()
}

fn has_password(part: &super::joined::Part) -> bool {
    part.password || part.below.iter().any(has_password)
}
