//! Where a text was last seen that `wait "text" gone` no longer finds, so
//! that a row that scrolled away is not taken for one that is gone.
//!
//! A list can have rows that its app makes no element for, and a long text
//! may be read in part (`State::rows_unread`, `State::text_unread`). A text
//! that was in one of those can still be there. One that was seen anywhere
//! else is gone when it is no longer seen, and so is one that was never
//! seen: windows with a long list are many, and in them a "Loading" that
//! went before the first look would be waited for in vain.

use crate::perception::{Element, Role, Snapshot};

/// What one of the elements that held the text was in.
enum Place {
    /// It was a text that was not read whole.
    Text(Label),
    /// It was in a row of a list that was not loaded whole, between two
    /// others. None where that row was the first loaded, or the last.
    Row {
        list: Label,
        before: Option<Row>,
        after: Option<Row>,
    },
}

/// What tells an element from others in another reading.
#[derive(PartialEq, Eq)]
struct Label(Role, String);

/// A row by what the OS tells it by and by all that it lists.
#[derive(PartialEq, Eq)]
struct Row(Option<u64>, Vec<(Role, String, Option<String>)>);

/// The places in lists and texts that were not read whole. Empty when the
/// text was nowhere, or nowhere else.
#[derive(Default)]
pub(super) struct LastSeen(Vec<Place>);

impl LastSeen {
    /// Where `snapshot` has the elements that `holds` the text. None when it
    /// has none.
    pub fn of(snapshot: &Snapshot, holds: impl Fn(&Element) -> bool) -> Option<Self> {
        let all = snapshot.elements();
        let held: Vec<usize> = (0..all.len()).filter(|&at| holds(&all[at])).collect();
        let place = |&at: &usize| {
            if all[at].state.text_unread {
                return Some(Place::Text(label(&all[at])));
            }
            let list = above(all, at).find(|&list| all[list].state.rows_unread)?;
            let rows = rows(all, list);
            let row = rows.iter().rposition(|&row| row <= at)?;
            let read = |place: usize| rows.get(place).map(|&row| read(snapshot, row));
            Some(Place::Row {
                list: label(&all[list]),
                before: row.checked_sub(1).and_then(read),
                after: read(row + 1),
            })
        };
        (!held.is_empty()).then(|| Self(held.iter().filter_map(place).collect()))
    }

    /// Whether the text can still be in a part of `now` that was not read,
    /// where `now` does not show it.
    pub fn may_be_unread(&self, now: &Snapshot) -> bool {
        let all = now.elements();
        self.0.iter().any(|place| match place {
            Place::Text(text) => all
                .iter()
                .any(|element| element.state.text_unread && label(element) == *text),
            Place::Row {
                list,
                before,
                after,
            } => {
                let that = |&at: &usize| all[at].state.rows_unread && label(&all[at]) == *list;
                let lists: Vec<usize> = (0..all.len()).filter(that).collect();
                let went = |&list: &usize| went(now, list, (before.as_ref(), after.as_ref()));
                !lists.is_empty() && !lists.iter().any(went)
            }
        })
    }
}

/// Whether the rows that stood on the two sides of one are now side by side
/// in the list at `list`: loaded rows have no gap, so that one is no more. In
/// place of a side it did not have, the list must be at that end.
fn went(now: &Snapshot, list: usize, (before, after): (Option<&Row>, Option<&Row>)) -> bool {
    let all = now.elements();
    let rows = rows(all, list);
    let is = |row: Option<&usize>, was: &Row| row.is_some_and(|&row| read(now, row) == *was);
    let scrolled = all[list].state.scrolled;
    match (before, after) {
        (Some(before), Some(after)) => {
            (rows.windows(2)).any(|pair| is(pair.first(), before) && is(pair.last(), after))
        }
        (None, Some(after)) => scrolled == Some(0) && is(rows.first(), after),
        (Some(before), None) => scrolled == Some(100) && is(rows.last(), before),
        (None, None) => false,
    }
}

fn label(element: &Element) -> Label {
    Label(element.role, element.name.clone())
}

/// The places of the elements that the one at `at` is inside, the nearest
/// first.
fn above(all: &[Element], at: usize) -> impl Iterator<Item = usize> {
    let mut depth = all[at].depth;
    (0..at).rev().filter(move |&place| {
        let around = all[place].depth < depth;
        depth = depth.min(all[place].depth);
        around
    })
}

/// The end of what is inside the element at `at`.
fn end(all: &[Element], at: usize) -> usize {
    let inside = all[at + 1..].iter();
    let inside = inside.take_while(|element| element.depth > all[at].depth);
    at + 1 + inside.count()
}

/// The places of the rows of the list at `list`, those in its groups too.
fn rows(all: &[Element], list: usize) -> Vec<usize> {
    let (mut rows, mut at, end_of_list) = (Vec::new(), list + 1, end(all, list));
    while at < end_of_list {
        if all[at].role == Role::ListItem {
            rows.push(at);
            at = end(all, at);
        } else {
            at += 1;
        }
    }
    rows
}

fn read(snapshot: &Snapshot, row: usize) -> Row {
    let all = snapshot.elements();
    let listed = all[row..end(all, row)].iter();
    let listed = listed.map(|part| (part.role, part.name.clone(), part.value.clone()));
    Row(snapshot.identity(all[row].id), listed.collect())
}
