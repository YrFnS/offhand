//! A table in the text form of a snapshot: one line for each row, its cells
//! from left to right, each under the number it has.
//!
//! ```text
//! #10 table "Orders" scroll 0%
//!  row #12 "Name" click | #13 "Pieces" click
//!  #15 listitem selected select: #16 "Apple" | #17 "3" set | #19 link "Edit" click
//! ```
//!
//! A table as its app lists it is a flat run of cells, a line for each, whose
//! names repeat the row and the column or say nothing. Read so, it costs more
//! and is easy to misread. On one line a cell is told by its place: under the
//! head of its column, which is the first line as a rule.
//!
//! What a cell prints is what a person sees in it: its value, or its name
//! where it has none, or the text inside it. The words that are only its
//! app's own names for it stay out, and are in the JSON form. What can be
//! acted on inside a cell keeps its number, its role and its commands.
//!
//! Only what reads as a table is laid out so. One with a single column, with
//! another table in it or with much in one cell, as a page laid out by a
//! table has, is listed as anything else is, and so is what a search found.

use super::cut::Most;
use super::element::Element;
use super::role::Role;
use super::text_form::{line, words};
use super::view::View;
use crate::text::quote;

/// The most things to act on that one cell may hold.
const HOLDS: usize = 6;

/// What stands for a cell that says nothing, so that the ones after it keep
/// their place.
const EMPTY: &str = "-";

/// One element and everything below it, in tree order.
type Tree<'a> = &'a [Element];

/// A row to print on one line.
pub(super) struct Row<'a> {
    /// The element that is the row. None where the app lists the cells alone.
    head: Option<&'a Element>,
    cells: Vec<Tree<'a>>,
}

impl Row<'_> {
    /// The ids of its first element and of its last.
    fn ids(&self) -> (u32, u32) {
        let last = self.cells.last().and_then(|cell| cell.last());
        let first = self
            .head
            .or(self.cells.first().and_then(|cell| cell.first()));
        (first.map_or(0, |one| one.id), last.map_or(0, |one| one.id))
    }

    /// The row's line, without what goes before it on that line.
    fn print(&self, printed: &dyn Fn(&Element) -> bool, most: Most) -> String {
        let cells: Vec<String> = (self.cells.iter())
            .map(|cell| print_cell(cell, printed, most))
            .collect();
        let cells = cells.join(" | ");
        match self.head.filter(|head| printed(head)) {
            None => format!("row {cells}"),
            Some(head) => {
                let mut head = head.clone();
                // Named after what is in it, as a page names a row.
                let mut texts = self.cells.iter().map(|cell| label(cell));
                if texts.all(|text| head.name.contains(&text)) {
                    head.name.clear();
                }
                let mut said = String::new();
                line(&mut said, 0, &head, most);
                format!("{}: {cells}", said.trim_end())
            }
        }
    }
}

/// What is directly below the first element of `tree`.
fn below(tree: Tree<'_>) -> Vec<Tree<'_>> {
    let Some((root, mut rest)) = tree.split_first() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    while let Some(first) = rest.first() {
        debug_assert!(first.depth == root.depth + 1, "tree order");
        let deeper = |element: &&Element| element.depth > first.depth;
        let end = 1 + rest[1..].iter().take_while(deeper).count();
        let (one, after) = rest.split_at(end);
        found.push(one);
        rest = after;
    }
    found
}

/// What `element` shows a person: its value, or its name where it has none.
fn shows(element: &Element) -> &str {
    element.value.as_deref().unwrap_or(&element.name)
}

/// What a cell shows: what it says itself, or the texts inside it.
fn label(cell: Tree<'_>) -> String {
    let Some((root, inside)) = cell.split_first() else {
        return String::new();
    };
    let own = shows(root);
    let texts = inside.iter().filter(|one| is_text(one)).map(shows);
    let texts: Vec<&str> = texts.filter(|text| !text.trim().is_empty()).collect();
    // A page can name a cell by something else than the text in it, as
    // `aria-label="Status"` over "Failed", and a person sees the text.
    let told = root.value.is_some() || texts.iter().all(|text| own.contains(text.trim()));
    if told && !own.trim().is_empty() {
        return own.to_owned();
    }
    texts.join(" ")
}

fn is_text(element: &Element) -> bool {
    element.role == Role::Text && !element.capabilities.any()
}

/// Whether the word for the role of a cell tells more than that it is one.
const fn tells(role: Role) -> bool {
    !matches!(
        role,
        Role::Other | Role::ListItem | Role::Text | Role::Group
    )
}

/// What is in a cell beside the cell itself and its texts.
fn controls<'a>(
    cell: Tree<'a>,
    printed: &'a dyn Fn(&Element) -> bool,
) -> impl Iterator<Item = &'a Element> {
    let inside = cell.get(1..).unwrap_or_default().iter();
    inside.filter(move |one| printed(one) && !is_text(one))
}

fn print_cell(cell: Tree<'_>, printed: &dyn Fn(&Element) -> bool, most: Most) -> String {
    let Some(root) = cell.first() else {
        return EMPTY.to_owned();
    };
    let whole = |element: &Element| {
        let mut said = String::new();
        line(&mut said, 0, element, most);
        said.trim_end().to_owned()
    };
    let controls: Vec<&Element> = controls(cell, printed).collect();
    let label = label(cell);
    let mut parts = Vec::new();
    // A cell that shows nothing but its one link is that link.
    let said = |element: &&Element| element.role.word() != "image" && shows(element) == label;
    let told = !root.capabilities.any() && controls.iter().any(said);
    let texts = cell
        .iter()
        .any(|one| printed(one) && (one.id == root.id || is_text(one)));
    if texts && !told && (!label.is_empty() || printed(root)) {
        if tells(root.role) {
            let mut root = root.clone();
            if root.value.is_some() {
                root.name.clear();
            }
            parts.push(whole(&root));
            if shows(&root) != label {
                parts.push(quote(&most.of_cell(&label), usize::MAX));
            }
        } else {
            let text = quote(&most.of_cell(&label), usize::MAX);
            parts.push(format!("#{} {text}{}", root.id, words(root)));
        }
    }
    parts.extend(controls.into_iter().map(whole));
    if parts.is_empty() {
        return EMPTY.to_owned();
    }
    parts.join(", ")
}

/// The rows of `table`: what is in it that holds cells, a group that only
/// holds rows opened, or the cells themselves where there is nothing else,
/// those of one height on the screen together.
fn rows(table: Tree<'_>) -> Option<Vec<Row<'_>>> {
    let mut rows = Vec::new();
    let mut alone: Vec<Tree<'_>> = Vec::new();
    for part in below(table) {
        let holds = below(part);
        let holds_rows = holds.iter().any(|one| below(one).len() > 1);
        if holds.is_empty() {
            alone.push(part);
        } else if holds_rows && part[0].role == Role::Group {
            rows.extend(holds.into_iter().map(|row| Row {
                head: row.first(),
                cells: below(row),
            }));
        } else {
            rows.push(Row {
                head: part.first(),
                cells: holds,
            });
        }
    }
    if rows.is_empty() {
        // One line would tell nothing of which is above which.
        for cell in alone {
            let place = cell[0].bounds?;
            let beside = |row: &&mut Row<'_>| {
                let first = row.cells[0][0].bounds;
                first.is_some_and(|first| (first.y, first.height) == (place.y, place.height))
            };
            match rows.last_mut().filter(beside) {
                Some(row) => row.cells.push(cell),
                None => rows.push(Row {
                    head: None,
                    cells: vec![cell],
                }),
            }
        }
    }
    // Something else beside the rows, as a scroll bar, is listed on its own.
    rows.retain(|row| row.cells.len() > 1);
    let told = rows.len() > 1 || rows.iter().any(|row| row.head.is_some());
    told.then_some(rows)
}

/// `rows`, unless one of them has more in a cell than a line can tell.
fn told<'a>(table: Tree<'a>, printed: &dyn Fn(&Element) -> bool) -> Vec<Row<'a>> {
    let nested = |one: &Element| one.role == Role::Table;
    if table[1..].iter().any(nested) {
        return Vec::new();
    }
    let rows = rows(table).unwrap_or_default();
    let mut cells = rows.iter().flat_map(|row| &row.cells);
    if cells.any(|cell| controls(cell, printed).count() > HOLDS) {
        return Vec::new();
    }
    rows
}

impl<'a> View<'a> {
    /// The lines of the rows of the tables printed, by the id of the first
    /// element of each row, with the id of its last.
    pub(super) fn rows(&self) -> Vec<(u32, u32, String)> {
        if !self.plain {
            return Vec::new();
        }
        // Both are in the order of their ids.
        let printed = |element: &Element| {
            let found = self
                .elements
                .binary_search_by_key(&element.id, |one| one.id);
            found.is_ok()
        };
        let mut lines = Vec::new();
        for (at, table) in self.all.iter().enumerate() {
            if table.role != Role::Table {
                continue;
            }
            let deeper = |element: &&Element| element.depth > table.depth;
            let end = at + 1 + self.all[at + 1..].iter().take_while(deeper).count();
            for row in told(&self.all[at..end], &printed) {
                let (first, last) = row.ids();
                let shown = |element: &Element| (first..=last).contains(&element.id);
                // One that is off the screen is left out with all it holds.
                if self.elements.iter().any(|element| shown(element)) {
                    lines.push((first, last, row.print(&printed, self.most)));
                }
            }
        }
        lines
    }
}
