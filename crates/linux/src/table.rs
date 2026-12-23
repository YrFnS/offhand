//! The part of a big table that its window shows. A spreadsheet says it
//! has 2,147,483,647 cells and a list of 20,000 orders has 40,000, so such
//! a table is not listed whole: the app is asked which cells are at points
//! of its place on the screen, and for every cell of the rows and the
//! columns those are in. Four trips, whatever the size of the table.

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
/// row is high, and than a column is wide but for a sliver of one at the
/// edge.
const DOWN: usize = 10;
const ACROSS: usize = 20;

/// The most points down, and across: 5,000 pixels of one, 10,000 of the
/// other. A window or a table can say it is of any size.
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
    // Down the first column, and across the row in the middle.
    let down = (0..height).step_by(DOWN).take(POINTS);
    let down = down.map(|y| (view.x + width.min(3) - 1, view.y + y));
    let across = (0..width).step_by(ACROSS).take(POINTS).chain([width - 1]);
    let across = across.map(|x| (view.x + x, view.y + height / 2));
    let mut asked = Vec::new();
    for (x, y) in down.chain(across) {
        asked.push(at_point(bus, table, x, y)?);
    }
    let points = asked.len();
    let mut met: Vec<Node> = Vec::new();
    for cell in trip(bus, &asked)?.iter().filter_map(|at| object(at, false)) {
        if !met.contains(&cell) {
            met.push(cell);
        }
    }
    let mut asked = Vec::new();
    for size in ["NRows", "NColumns"] {
        asked.push(bus.method(&table.app, &table.path, PROPERTIES, "Get", &(TABLE, size))?);
    }
    for cell in &met {
        let place = (TABLE_CELL, "Position");
        asked.push(bus.method(&cell.app, &cell.path, PROPERTIES, "Get", &place)?);
    }
    let said = trip(bus, &asked)?;
    let (size, places) = said.split_at(2);
    let places: Vec<(i32, i32)> = places.iter().filter_map(held).collect();
    if places.is_empty() {
        return Ok(None);
    }
    let mut rows = filled(places.iter().map(|at| at.0).collect(), points);
    let columns = filled(places.iter().map(|at| at.1).collect(), points);
    rows.truncate(most / columns.len());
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

/// The rows, or the columns, that `met` names, in order, with those between
/// two of them: a point meets a joined cell at its first row, and none of a
/// column narrower than the points are apart. Where more lie between two
/// than there were `points`, the view does not go on from the one to the
/// other, as below a heading that stays while the rows scroll.
fn filled(mut met: Vec<i32>, points: usize) -> Vec<i32> {
    met.sort_unstable();
    met.dedup();
    let mut all: Vec<i32> = Vec::new();
    for at in met {
        if let Some(&last) = all.last()
            && usize::try_from(i64::from(at) - i64::from(last)).is_ok_and(|gap| gap <= points)
        {
            all.extend(last + 1..at);
        }
        all.push(at);
    }
    all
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
