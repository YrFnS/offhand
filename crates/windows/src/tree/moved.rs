//! Whose columns an answer holds, when a list changed while it was read.
//!
//! The system's list knows a row by its place alone. The names of the rows
//! come with the tree and the columns with a later request for each row, so
//! by then another row can be at the place: in a list that got a row on top
//! every 100 ms, every row had the columns of the one above it (Windows 11,
//! `ListView` of Windows Forms). But an answer has the name and the columns
//! of one row, so it goes to the row it names, wherever that one was.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// A row of the tree, and what its app answered for its place later.
pub(super) struct Asked<L, H> {
    /// The list the row is in.
    pub list: L,
    /// Its name in the tree.
    pub name: String,
    /// The name and what it holds of the row that was at the place by then.
    /// None when it was not asked or did not answer.
    pub answer: Option<(String, H)>,
}

/// What each of `rows` holds. In a list where an answer has another name than
/// the row that was asked, a row gets the answer with its own name. It gets
/// none when another row has that name, or when two answers with it differ:
/// nothing says which is whose.
///
/// shortcut: rows that all have one name can change places unseen, since
/// nothing but their columns tells them apart; ask for each row twice should
/// an app need it.
pub(super) fn whose<L: Copy + Eq + Hash, H: Clone + PartialEq>(
    rows: &[Asked<L, H>],
) -> Vec<Option<H>> {
    let (mut moved, mut called) = (HashSet::new(), HashMap::new());
    let mut answers = HashMap::new();
    for Asked { list, name, answer } in rows {
        *called.entry((*list, name)).or_insert(0) += 1;
        let Some((now, held)) = answer else { continue };
        if now != name {
            moved.insert(*list);
        }
        let one = answers.entry((*list, now)).or_insert(Some(held));
        if *one != Some(held) {
            *one = None;
        }
    }
    let of = |row: &Asked<L, H>| {
        let key = (row.list, &row.name);
        if !moved.contains(&row.list) {
            return row.answer.as_ref().map(|(_, held)| held.clone());
        }
        let one = answers.get(&key).filter(|_| called[&key] == 1)?;
        one.cloned()
    };
    rows.iter().map(of).collect()
}
