//! The part of a big table that its window shows. A spreadsheet says it
//! has 2,147,483,647 cells and a list of 20,000 orders has 40,000, so such
//! a table is not listed whole: the app is asked which cells are at points
//! of its place on the screen, and for every cell of the rows and the
//! columns those are in. Five trips, whatever the size of the table.

use std::collections::BTreeSet;

use offhand_core::error::Error;
use offhand_core::perception::Bounds;

use crate::action_names::Trip;
use crate::atspi::{Node, at_point, held, object};
use crate::bus::{Bus, PROPERTIES};

const TABLE: &str = "org.a11y.atspi.Table";
const TABLE_CELL: &str = "org.a11y.atspi.TableCell";

/// The most children of a table that are all read, in view or not.
pub(crate) const WHOLE: i32 = 2000;

/// How far apart the points are, down and across, in pixels: less than a
/// row is high and than a column is wide, but for a sliver of one.
const APART: usize = 10;

/// The most points down, and across: 5,000 pixels. A window or a table can
/// say it is of any size.
const POINTS: usize = 500;

/// The cells in view, the heads of their columns before them, and which
/// part of the table that is, in words.
pub(crate) struct Shown {
    pub(crate) cells: Vec<Node>,
    pub(crate) part: String,
}

/// The part of `table` in `view`, its place in the window, of `most` cells
/// at most. None when it shows no cell that says its place in the table.
pub(crate) fn shown(
    bus: &mut Bus,
    table: &Node,
    view: Bounds,
    most: usize,
    trip: Trip,
) -> Result<Option<Shown>, Error> {
    let (width, height) = (view.width.cast_signed(), view.height.cast_signed());
    let (left, top) = (|x| view.x.saturating_add(x), |y| view.y.saturating_add(y));
    // Down the first column, and then across the row in the middle of what
    // that met: a table may have fewer rows than its place has room for.
    let edge = left(width.min(3) - 1);
    let down = (0..height).step_by(APART).take(POINTS);
    let down: Vec<(i32, i32)> = down.map(|y| (edge, top(y))).collect();
    let met = cells_at(bus, table, &down, trip)?;
    let across = met
        .get(met.len() / 2)
        .map_or(top(height / 2), |cell| cell.1);
    let steps = (0..width).step_by(APART).take(POINTS).chain([width - 1]);
    let steps: Vec<(i32, i32)> = steps.map(|x| (left(x), across)).collect();
    let mut cells = cells_at(bus, table, &steps, trip)?;
    cells.extend(met);
    let mut asked = Vec::new();
    for size in ["NRows", "NColumns"] {
        asked.push(bus.method(&table.app, &table.path, PROPERTIES, "Get", &(TABLE, size))?);
    }
    for (cell, _) in &cells {
        for fact in ["Position", "RowSpan", "ColumnSpan"] {
            let fact = (TABLE_CELL, fact);
            asked.push(bus.method(&cell.app, &cell.path, PROPERTIES, "Get", &fact)?);
        }
    }
    let said = trip(bus, &asked)?;
    let (size, places) = said.split_at(2);
    let (mut rows, mut columns) = (BTreeSet::new(), BTreeSet::new());
    for [at, high, wide] in places.as_chunks::<3>().0 {
        if let Some((row, column)) = held::<(i32, i32)>(at) {
            cover(&mut rows, row, held(high));
            cover(&mut columns, column, held(wide));
        }
    }
    if rows.is_empty() {
        return Ok(None);
    }
    let columns: Vec<i32> = columns.into_iter().take(most).collect();
    let rows = rows.into_iter().take(most / columns.len().max(1));
    let rows: Vec<i32> = rows.collect();
    let mut asked = Vec::new();
    for column in &columns {
        asked.push(bus.method(&table.app, &table.path, TABLE, "GetColumnHeader", column)?);
    }
    for row in &rows {
        for column in &columns {
            let at = (*row, *column);
            asked.push(bus.method(&table.app, &table.path, TABLE, "GetAccessibleAt", &at)?);
        }
    }
    let cells = trip(bus, &asked)?;
    let of = |size| held::<i32>(size).unwrap_or(0);
    Ok(Some(Shown {
        cells: cells.iter().filter_map(|at| object(at, false)).collect(),
        part: format!(
            "rows {} of {}, columns {} of {}",
            ranges(&rows),
            of(&size[0]),
            ranges(&columns),
            of(&size[1]),
        ),
    }))
}

/// The cells of `table` at `points`, each once, with how far down the
/// first point that met it is.
fn cells_at(
    bus: &mut Bus,
    table: &Node,
    points: &[(i32, i32)],
    trip: Trip,
) -> Result<Vec<(Node, i32)>, Error> {
    let mut asked = Vec::new();
    for (x, y) in points {
        asked.push(at_point(bus, table, *x, *y)?);
    }
    let mut met: Vec<(Node, i32)> = Vec::new();
    for (at, (_, y)) in trip(bus, &asked)?.iter().zip(points) {
        if let Some(cell) = object(at, false)
            && !met.iter().any(|(other, _)| *other == cell)
        {
            met.push((cell, *y));
        }
    }
    Ok(met)
}

/// Adds to `all` the row, or the column, that a cell begins at and the
/// others it is joined over: one, where its app does not say how many. It
/// holds `POINTS` at most, more than any view shows.
fn cover(all: &mut BTreeSet<i32>, first: i32, span: Option<i32>) {
    let last = first.saturating_add(span.unwrap_or(1).max(1) - 1);
    for at in first..=last {
        if all.len() == POINTS {
            break;
        }
        all.insert(at);
    }
}

/// `at`, which is in order, counted from one as a person counts: `1, 7-9`.
fn ranges(at: &[i32]) -> String {
    let runs = at.chunk_by(|one, next| one + 1 == *next);
    let run = |run: &[i32]| match (run.first(), run.last()) {
        (Some(first), Some(last)) if first < last => {
            format!("{}-{}", i64::from(*first) + 1, i64::from(*last) + 1)
        }
        (first, _) => first.map_or_else(String::new, |only| (i64::from(*only) + 1).to_string()),
    };
    runs.map(run).collect::<Vec<_>>().join(", ")
}

/// What of `table` lies inside `window`: a table may be larger than the
/// window that scrolls it.
pub(crate) fn in_view(table: Bounds, window: Bounds) -> Option<Bounds> {
    let ends = |at: i32, size: u32| i64::from(at) + i64::from(size);
    let (x, y) = (table.x.max(window.x), table.y.max(window.y));
    let right = ends(table.x, table.width).min(ends(window.x, window.width));
    let bottom = ends(table.y, table.height).min(ends(window.y, window.height));
    let width = u32::try_from(right - i64::from(x)).ok()?;
    let height = u32::try_from(bottom - i64::from(y)).ok()?;
    (width > 0 && height > 0).then_some(Bounds {
        x,
        y,
        width,
        height,
    })
}
