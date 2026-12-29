//! Tests for `joined`, over a table as Windows Forms on a .NET Framework
//! before 4.8 lists one: a row and its cells have no runtime id, and each is
//! named by its place whatever row is there.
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

use super::held::{Held, Holdings, of_window};
use super::held_tests::{Field, made, made_of, one_reader};
use super::joined::{by_id, join, own, part, unless_alone};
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

/// An element with the runtime id `id`, or with none. In the answer it is
/// the element `of.1` and holds `of.0`.
fn one(id: Option<i32>, name: &str, of: Option<(&str, u32)>, below: Vec<Part>) -> Part {
    Part {
        id: id.map(|id| vec![id]),
        kind: (UIA_DataItemControlTypeId.0, name.to_owned(), false, false),
        of: of.map(|(text, live)| (held(text), live)),
        below,
        ..Part::default()
    }
}

/// The rows of a table that has the rows numbered `order` from its top, as
/// the tree lists them, or as the `answer` does. A cell may hold something
/// and a row may not.
fn rows(order: &[u32], answer: bool) -> Vec<Part> {
    let row = |(place, &row): (usize, &u32)| {
        let cell = |column: &str, live| Part {
            listed: true,
            ..one(
                None,
                &format!("{column} Row {place}"),
                answer.then_some((&format!("{column} {row}"), live)),
                Vec::new(),
            )
        };
        let cells = vec![cell("City", row * 10 + 1), cell("Note", row * 10 + 2)];
        let text = format!("City {row};Note {row}");
        let of = answer.then_some((text.as_str(), row * 10));
        one(None, &format!("Row {place}"), of, cells)
    };
    order.iter().enumerate().map(row).collect()
}

/// A window with a button and a table of `rows`, as the tree has it and as
/// the answer does: the answer lists all that the tree does.
fn window(rows: Vec<Part>) -> Part {
    let button = one(Some(2), "Count", None, Vec::new());
    one(
        Some(1),
        "stand-in",
        None,
        vec![button, one(Some(3), "", None, rows)],
    )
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
    let joined = join(&window(rows(&[row], false)), &window(rows(&[row], true)));
    texts(&joined)[3..].to_vec()
}

/// What is joined to a window whose table has the `rows` in the tree and
/// those of `answer` in the answer.
fn joined(tree: &[u32], answer: Vec<Part>) -> Vec<Option<(String, u32)>> {
    texts(&join(&window(rows(tree, false)), &window(answer)))
}

/// What a read lists of each row of a table and of its cells, where the
/// table had the rows `then` when its tree was asked for and `now` when
/// the second answer was: the text, and the element under the handle.
fn read(then: &[u32], now: &[u32]) -> Vec<Vec<(String, u32)>> {
    let joined = join(&window(rows(then, false)), &window(rows(now, true)));
    let table = Joined::at(Some(&joined), 1);
    let one = |part: &Part, joined: Option<&Joined>| {
        // The tree's own element, and what it says when it is asked alone.
        let (said, element) = part.of.as_ref().expect("it is of an answer");
        let (listed, held) = own(element, joined);
        let text = held.unwrap_or(said).described.clone();
        (text.unwrap_or_default(), *listed)
    };
    let row = |(place, row): (usize, &Part)| {
        let joined = Joined::at(table, place);
        let cells = row.below.iter().enumerate();
        let cells = cells.map(|(at, cell)| one(cell, Joined::at(joined, at)));
        [one(row, joined)].into_iter().chain(cells).collect()
    };
    rows(then, true).iter().enumerate().map(row).collect()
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
fn a_region_is_the_answers_where_the_answer_has_it_as_the_tree_does() {
    let tree = window(rows(&[1, 2], false));
    assert!(tree.lists_one_without_an_id() && !window(Vec::new()).lists_one_without_an_id());
    let joined = join(&tree, &window(rows(&[1, 2], true)));
    // The window, the button and the table have an id, and are the tree's.
    let all = [vec![None; 3], joined_to(1), joined_to(2)].concat();
    assert_eq!(texts(&joined), all);
    // A row, which may hold nothing, is the answer's as its cells are.
    assert_eq!(all[3], Some(("City 1;Note 1".to_owned(), 10)));
    assert_eq!(all[8], Some(("Note 2".to_owned(), 22)));
    // The places are those of the tree, for whoever walks it again.
    let table = Joined::at(Some(&joined), 1);
    let note = Joined::at(Joined::at(table, 1), 1);
    assert_eq!(note.map(texts), Some(vec![all[8].clone()]));
    assert_eq!(Joined::at(table, 7), None);
    assert_eq!(Joined::at(None::<&Joined>, 0), None);
    // One with an id inside a region is the tree's, and so is what is below
    // it unless the answer has that as the tree does: a region of its own.
    let field = |of, inside| one(Some(4), "Name", None, vec![one(None, "In", of, inside)]);
    let with = |field: Part, answer| [rows(&[1], answer), vec![field]].concat();
    let tree = window(with(field(None, Vec::new()), false));
    let came = vec![one(None, "Came", Some(("came", 6)), Vec::new())];
    let same = join(
        &tree,
        &window(with(field(Some(("in", 5)), Vec::new()), true)),
    );
    let other = join(&tree, &window(with(field(Some(("in", 5)), came), true)));
    let inside = Some(("in".to_owned(), 5));
    assert_eq!(
        texts(&same),
        [vec![None; 3], joined_to(1), vec![None, inside]].concat()
    );
    assert_eq!(
        texts(&other),
        [vec![None; 3], joined_to(1), vec![None; 2]].concat()
    );
}

#[test]
fn a_table_sorted_between_the_two_requests_is_listed_as_the_answer_has_it() {
    // Every name is where it was, so the answer has the table as the tree
    // does: the first row of the tree was the row 1, and now the row 3 is.
    let listed = read(&[1, 2, 3], &[3, 2, 1]);
    assert_eq!(listed[0][0], ("City 3;Note 3".to_owned(), 30));
    assert_eq!(listed[2][2], ("Note 1".to_owned(), 12));
    // A row came as well, so the table is the tree's: each is asked alone.
    let alone = read(&[1, 2, 3], &[4, 3, 2, 1]);
    assert_eq!(alone[0][0], ("City 1;Note 1".to_owned(), 10));
    for now in [
        vec![1, 2, 3],
        vec![3, 2, 1],
        vec![2, 3, 1],
        vec![4, 3, 2, 1],
    ] {
        for row in read(&[1, 2, 3], &now) {
            for (text, live) in &row {
                assert_eq!(*text, text_of(*live), "the handle is of another element");
                assert_eq!(
                    live / 10,
                    row[0].1 / 10,
                    "a row is listed over another's cells"
                );
            }
        }
    }
}

#[test]
fn a_region_that_changed_between_the_two_requests_stays_the_trees() {
    let nothing = vec![None; 9];
    // A row came at the end, or on top: every name before it is where it was.
    assert_eq!(joined(&[1, 2], rows(&[1, 2, 3], true)), nothing);
    assert_eq!(joined(&[1, 2], rows(&[3, 1, 2], true)), nothing);
    // One went, or all.
    assert_eq!(joined(&[1, 2], rows(&[1], true)), nothing);
    assert_eq!(joined(&[1, 2], Vec::new()), nothing);
    // A cell is of another type, or has another pattern.
    for change in 0..3 {
        let mut answer = rows(&[1, 2], true);
        let kind = &mut answer[1].below[1].kind;
        match change {
            0 => kind.0 += 1,
            1 => kind.2 = true,
            _ => kind.3 = true,
        }
        assert_eq!(joined(&[1, 2], answer), nothing);
    }
    // Another window answered.
    let tree = window(rows(&[1, 2], false));
    let other = one(Some(5), "stand-in", None, window(rows(&[1, 2], true)).below);
    assert_eq!(texts(&join(&tree, &other)), nothing);
    // A cell came into a row of one table: all of that table is the tree's,
    // and another table is the answer's. Each is found by its id, also
    // after an element came beside them.
    let table = |id, rows| one(Some(id), "", None, rows);
    let both = |first, second, more| {
        let tables = vec![table(3, first), table(5, second)];
        one(Some(1), "stand-in", None, [more, tables].concat())
    };
    let tree = both(rows(&[1, 2], false), rows(&[3], false), Vec::new());
    let mut changed = rows(&[1, 2], true);
    let came = one(None, "Kind Row 1", Some(("came", 7)), Vec::new());
    changed[1].below.insert(0, came);
    let beside = vec![one(Some(8), "Came", None, Vec::new())];
    for more in [Vec::new(), beside] {
        let answer = both(changed.clone(), rows(&[3], true), more);
        let all = [vec![None; 9], joined_to(3)].concat();
        assert_eq!(texts(&join(&tree, &answer)), all);
    }
}

#[test]
fn a_region_with_one_that_did_not_say_what_it_holds_stays_the_trees() {
    let mut answer = rows(&[1], true);
    answer[0].below[1].of = None;
    assert_eq!(joined(&[1], answer), vec![None; 6]);
    // Each of it is asked alone, as each was before there was a join.
    assert_eq!(unless_alone(false, Err(E_FAIL.into())), Ok(None));
    assert_eq!(
        unless_alone(false, Ok(held("said"))),
        Ok(Some(held("said")))
    );
    // One with an id fails the read, as it did.
    assert_eq!(unless_alone(true, Err(E_FAIL.into())), Err(E_FAIL.into()));
}

#[test]
fn nothing_is_joined_at_or_below_a_password_field() {
    let secret = |part: Part| Part {
        password: true,
        ..part
    };
    let nothing = vec![None; 6];
    // The tree has one in the region, and the answer has it as another.
    let mut tree = window(rows(&[1], false));
    tree.below[1].below[0].below[0] = secret(tree.below[1].below[0].below[0].clone());
    assert_eq!(texts(&join(&tree, &window(rows(&[1], true)))), nothing);
    // The answer says that one of the region is one, or the table above it,
    // or the window: it is asked what none of them holds, and may list one
    // that came to be one.
    let tree = window(rows(&[1], false));
    for at in 0..3 {
        let mut answer = window(rows(&[1], true));
        match at {
            0 => answer.below[1].below[0].below[1].password = true,
            1 => answer.below[1].password = true,
            _ => answer.password = true,
        }
        assert_eq!(texts(&join(&tree, &answer)), nothing);
    }
    // A password field of the tree with an id, which the answer came to
    // list as another: nothing below it is joined, and what is beside is.
    let field = |answer: bool| {
        let of = answer.then_some(("hunter2", 7));
        let field = one(
            Some(9),
            "Password",
            None,
            vec![one(None, "In", of, Vec::new())],
        );
        window([rows(&[1], answer), vec![field]].concat())
    };
    let mut tree = field(false);
    tree.below[1].below[1].password = true;
    let all = [vec![None; 3], joined_to(1), vec![None; 2]].concat();
    assert_eq!(texts(&join(&tree, &field(true))), all);
    // One that came to be a password field is left out of the answer, and
    // what is inside it is in its place: the region is not as the tree's.
    let inner = |of| one(None, "Name", of, Vec::new());
    let group = one(None, "Name", None, vec![inner(None)]);
    let tree = window([rows(&[1], false), vec![group]].concat());
    let answer = window([rows(&[1], true), vec![inner(Some(("hunter2", 7)))]].concat());
    assert_eq!(texts(&join(&tree, &answer)), vec![None; 8]);
}

#[test]
fn what_the_answer_said_is_kept_without_a_request_and_never_inside_a_password_field() {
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
    let ask = reader.without_id();
    let mut properties = properties(&tree).expect("the tree says what it is");
    // Asked, the field says "made-up".
    assert_eq!(
        ask(&tree, &properties, Some(&held("joined"))),
        Some(Some(held("joined")))
    );
    let said = ask(&tree, &properties, None).flatten();
    assert_eq!(said.and_then(|held| held.value).as_deref(), Some("made-up"));
    properties.password = true;
    assert_eq!(ask(&tree, &properties, Some(&held("joined"))), Some(None));
}

#[test]
fn the_second_answer_has_what_the_tree_has_but_its_password_fields() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    // A window with a text field beside a password field, and a text.
    let window = Field(made(w!("made-up"), WS_POPUP | WS_VISIBLE, None));
    let child = |text, style: i32| {
        let style = WINDOW_STYLE(style as u32) | WS_CHILD | WS_VISIBLE;
        made(text, style, Some(window.0))
    };
    let (_beside, _secret) = (child(w!("beside"), 0), child(w!("secret"), ES_PASSWORD));
    let _text = made_of(
        w!("STATIC"),
        w!("text"),
        WS_CHILD | WS_VISIBLE,
        Some(window.0),
    );
    // SAFETY: the reader's objects are live, and the window is there.
    let (element, tree, answer) = unsafe {
        let element = reader.automation.ElementFromHandle(window.0);
        let element = element.expect("the window is an element");
        let tree = element.BuildUpdatedCache(&reader.tree_request);
        let answer = element.BuildUpdatedCache(&reader.joined_request);
        (
            element,
            tree.expect("it is read"),
            answer.expect("it answers"),
        )
    };
    let requests = (&reader.holdings_request, &reader.joined_request);
    let plain = of_window(&element, &tree, requests).expect("the fields answer");
    let tree = part(&tree, false).expect("the tree is read from its cache");
    let answer = part(&answer, true).expect("the answer is read from its cache");
    // Each of the ids in the order of `part`, and whether it is a password.
    fn ids(part: &super::joined::Part) -> Vec<(Option<Vec<i32>>, bool)> {
        let below = part.below.iter().flat_map(ids);
        [(part.id.clone(), part.password)]
            .into_iter()
            .chain(below)
            .collect()
    }
    let open = |ids: Vec<(_, bool)>| ids.into_iter().filter(|(_, password)| !password);
    let (in_tree, in_answer) = (ids(&tree), ids(&answer));
    assert_eq!(in_tree.len(), 4);
    assert_eq!(open(in_tree.clone()).collect::<Vec<_>>(), in_answer);
    assert_eq!(in_tree.iter().filter(|(_, password)| *password).count(), 1);
    // Every element has an id, so the request is the plain one, and what it
    // has by id is what the second answer would have: nothing of the text.
    assert!(!tree.lists_one_without_an_id() && plain.1.is_none());
    let mut holdings = Holdings::new();
    by_id(&answer, &mut holdings);
    assert_eq!((holdings.len(), &holdings), (2, &plain.0));
    // An element of the answer is read as one of the tree is, if it is kept.
    let (_, beside) = answer.below[0].of.as_ref().expect("it says what it holds");
    assert!(properties(beside).is_ok());
    assert!(cache::number(beside, UIA_NativeWindowHandlePropertyId).is_ok_and(|own| own != 0));
}
