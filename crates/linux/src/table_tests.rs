//! The read of a big table, against an app that answers as LibreOffice's
//! spreadsheet did: a cell for any row and column that is asked for, each
//! with its place in the table, and the ones on the screen by point.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::{ElementHandle, RawElement};
use zbus::Variant;
use zbus::message::Message;
use zbus::wire::ObjectPath;

use crate::action_names::Trip;
use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member, refuse};
use crate::table::{in_view, shown};
use crate::tree::{read_focused, read_tree};
use crate::tree_tests::{APP, SHOWN, Thing, flat, node, says};

const ROWS: i32 = 1_000_000;
const COLUMNS: i32 = 100;
/// The first row and column in view, and the size of a cell.
const FIRST: (i32, i32) = (500, 2);
const CELL: (i32, i32) = (80, 20);
/// Where the table is: ten rows and four columns of it.
const PLACE: (i32, i32, i32, i32) = (100, 50, 320, 200);
const FOCUSED: u64 = 1 << 12;

/// What the cell at `row` and `column` holds: every second row is empty.
fn text(row: i32, column: i32) -> String {
    if row % 2 == 0 {
        format!("text {row} {column}")
    } else {
        String::new()
    }
}

/// What the cell at `/cell/row/column` answers.
fn cell(call: &Message, path: &str) -> Option<Message> {
    let mut at = path.rsplit('/').map(str::parse::<i32>);
    let (column, row) = (at.next()?.ok()?, at.next()?.ok()?);
    let asked = call.body().deserialize::<(String, String)>();
    let property = asked.map(|(_, property)| property).unwrap_or_default();
    let focused = (row, column) == (501, 3);
    match (member(call).as_str(), property.as_str()) {
        ("GetRole", _) => back(call, &56_u32),
        ("GetState", _) => {
            let states = SHOWN | if focused { FOCUSED } else { 0 };
            back(call, &vec![states as u32, 0])
        }
        ("GetInterfaces", _) => {
            let offers = ["org.a11y.atspi.Text", "org.a11y.atspi.Component"];
            back(call, &offers.to_vec())
        }
        ("GetChildren", _) => back(call, &Vec::<(&str, ObjectPath<'_>)>::new()),
        ("GetExtents", _) => back(call, &((0, 0, CELL.0, CELL.1),)),
        ("GetText", _) => back(call, &text(row, column)),
        ("Get", "Name") => back(call, &Variant::from(format!("R{row}C{column}"))),
        ("Get", "Position") => back(call, &Variant::from((row, column))),
        _ => refuse(call, "org.freedesktop.DBus.Error.UnknownMethod"),
    }
}

/// The cell of row `.0` and column `.1` that shows in the row and the
/// column of the view that are given, if one does.
type Sees = fn((i32, i32)) -> Option<(i32, i32)>;

fn scrolled((down, across): (i32, i32)) -> Option<(i32, i32)> {
    Some((FIRST.0 + down, FIRST.1 + across))
}

/// An app whose window holds the table, which has in view what `sees` says.
fn app(test: &str, sees: Sees) -> Fake {
    let table = Thing {
        path: "/table",
        role: 55,
        states: SHOWN | 1 << 31,
        offers: &["Component", "Table"],
        extents: PLACE,
        ..Thing::default()
    };
    let frame = Thing {
        path: "/frame",
        role: 23,
        states: SHOWN,
        children: &["/table"],
        extents: (0, 0, 800, 600),
        ..Thing::default()
    };
    let things = vec![frame, table];
    Fake::start(test, move |call| {
        let header = call.header();
        let path = header.path()?.as_str().to_owned();
        if path.starts_with("/cell/") {
            return cell(call, &path);
        }
        let give = |row: i32, column: i32| {
            let path = format!("/cell/{row}/{column}");
            back(call, &(APP, ObjectPath::try_from(path).ok()?))
        };
        let body = call.body();
        let property = body.deserialize::<(String, String)>();
        let property = property.map(|(_, property)| property).unwrap_or_default();
        match (member(call).as_str(), property.as_str()) {
            ("GetAccessibleAtPoint", _) => {
                let (x, y, _) = body.deserialize::<(i32, i32, u32)>().ok()?;
                let inside = (PLACE.0..PLACE.0 + PLACE.2).contains(&x)
                    && (PLACE.1..PLACE.1 + PLACE.3).contains(&y);
                assert!(inside, "{x},{y} is outside the table");
                let at = ((y - PLACE.1) / CELL.1, (x - PLACE.0) / CELL.0);
                let null = ObjectPath::try_from("/org/a11y/atspi/null").ok()?;
                match sees(at) {
                    Some((row, column)) => give(row, column),
                    None => back(call, &(APP, null)),
                }
            }
            ("GetAccessibleAt", _) => {
                let (row, column) = body.deserialize::<(i32, i32)>().ok()?;
                give(row, column)
            }
            ("Get", "ChildCount") if path == "/table" => back(call, &Variant::from(i32::MAX)),
            ("Get", "NRows") => back(call, &Variant::from(ROWS)),
            ("Get", "NColumns") => back(call, &Variant::from(COLUMNS)),
            _ => says(&things, call),
        }
    })
}

fn tree(fake: &Fake, most: usize) -> RawElement {
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus");
    let read = read_tree(&mut bus, node("/frame"), most, &mut 1);
    read.expect("the tree").0
}

#[test]
fn of_a_big_table_the_cells_in_view_are_read_and_the_empty_ones_left_out() {
    let fake = app("big-table", scrolled);
    let tree = tree(&fake, 50_000);
    let all = flat(&tree);
    let part = "rows 501-510 of 1000000, columns 3-6 of 100";
    assert_eq!(all[1].value.as_deref(), Some(part));
    let cells: Vec<(&str, &str)> = all[2..]
        .iter()
        .map(|cell| (cell.name.as_str(), cell.value.as_deref().unwrap_or("none")))
        .collect();
    // Five of the ten rows hold a text, and one empty cell has the focus.
    assert_eq!(cells.len(), 5 * 4 + 1);
    assert_eq!(cells[0], ("R500C2", "text 500 2"));
    assert_eq!(cells[4], ("R501C3", ""));
    assert_eq!(cells[20], ("R508C5", "text 508 5"));
    let calls = fake.calls();
    assert!(
        calls
            .iter()
            .all(|call| !call.ends_with("/table GetChildren"))
    );
}

#[test]
fn a_big_table_stops_at_the_count_with_whole_rows_and_one_with_no_cell_in_view_is_empty() {
    let fake = app("big-table-most", scrolled);
    let cut = tree(&fake, 2 + 11);
    let part = "rows 501-502 of 1000000, columns 3-6 of 100";
    assert_eq!(flat(&cut)[1].value.as_deref(), Some(part));
    assert_eq!(flat(&cut).len(), 2 + 4 + 1);

    let unseen = tree(&app("big-table-unseen", |_| None), 50_000);
    assert_eq!(flat(&unseen).len(), 2);
    assert_eq!(flat(&unseen)[1].value, None);
}

#[test]
fn rows_that_stay_while_the_others_scroll_are_read_and_not_the_rows_between() {
    // The first row stays at the top, and a column far off at the right.
    let sees: Sees = |(down, across)| {
        let row = if down == 0 { 0 } else { FIRST.0 + down };
        Some((row, if across == 3 { i32::MAX - 1 } else { across }))
    };
    let tree = tree(&app("big-table-frozen", sees), 50_000);
    let all = flat(&tree);
    let part = "rows 1, 502-510 of 1000000, columns 1-3, 2147483647 of 100";
    assert_eq!(all[1].value.as_deref(), Some(part));
    assert_eq!(all[2].name, "R0C0");
    // A cell joined over rows 3 to 8 is met at the first of them.
    let sees: Sees = |(down, across)| Some((if down < 8 { down.min(2) } else { down }, across));
    let tree = self::tree(&app("big-table-joined", sees), 50_000);
    let part = "rows 1-10 of 1000000, columns 1-4 of 100";
    assert_eq!(flat(&tree)[1].value.as_deref(), Some(part));
}

#[test]
fn the_cell_that_has_the_keyboard_is_found_in_a_big_table() {
    let fake = app("big-table-keyboard", scrolled);
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus");
    let found = read_focused(&mut bus, node("/frame"), 50_000, ElementHandle(0));
    let found = found.expect("the search").expect("a focused cell");
    assert_eq!((found.name.as_str(), found.value), ("R501C3", None));
}

#[test]
fn a_table_of_any_size_is_asked_for_a_bounded_number_of_points() {
    let fake = app("big-table-points", |_| None);
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus");
    let view = Bounds {
        x: 0,
        y: 0,
        width: 2_000_000,
        height: 2_000_000,
    };
    // The first trip is the points; this one says how many and sends none.
    let count: Trip = |_, asked| Err(Error::new(ErrorCode::Io, asked.len().to_string()));
    let said = shown(&mut bus, &node("/table"), view, 50_000, count).err();
    assert_eq!(said.expect("no trip was made").message, "1001");
}

#[test]
fn the_view_of_a_table_is_what_its_window_shows_of_it() {
    let at = |x, y, width, height| Bounds {
        x,
        y,
        width,
        height,
    };
    let window = at(100, 100, 400, 300);
    assert_eq!(
        in_view(at(120, 150, 50, 60), window),
        Some(at(120, 150, 50, 60))
    );
    let tall = at(-20, -9_000, 200, 4_000_000_000);
    assert_eq!(in_view(tall, window), Some(at(100, 100, 80, 300)));
    assert_eq!(in_view(at(600, 100, 50, 50), window), None);
}
