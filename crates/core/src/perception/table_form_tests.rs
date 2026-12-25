//! A table printed by its rows, in each shape an app lists one in.

use super::*;
use crate::config::Limits;
use crate::platform::{ElementHandle, RawElement};

const PRESS: Capabilities = Capabilities {
    press: true,
    focus: false,
    set_value: false,
    chosen: false,
    option_or_text: false,
    typed: false,
    scroll: false,
    toggle: false,
    expand: false,
    select: false,
};
const EDIT: Capabilities = Capabilities {
    press: false,
    set_value: true,
    focus: true,
    ..PRESS
};
const NONE: Capabilities = Capabilities {
    press: false,
    ..PRESS
};

fn node(role: Role, name: &str, can: Capabilities, children: Vec<RawElement>) -> RawElement {
    let mut node = RawElement::new(ElementHandle(0), role, name);
    (node.capabilities, node.children) = (can, children);
    node
}

fn leaf(role: Role, name: &str, can: Capabilities) -> RawElement {
    node(role, name, can, Vec::new())
}

fn holds(role: Role, children: Vec<RawElement>) -> RawElement {
    node(role, "", NONE, children)
}

/// What an unfiltered look prints of `table` in a window, without the
/// window's own line.
fn printed(table: RawElement) -> String {
    look(table, &Filter::default())
}

fn look(table: RawElement, filter: &Filter) -> String {
    let window = node(Role::Window, "Orders", NONE, vec![table]);
    let snapshot = Snapshot::from_tree(window);
    let view = snapshot.view(filter, &Limits::default());
    let text = view.expect("no unknown subtree").to_text();
    let text = text.strip_prefix("#1 window \"Orders\"\n");
    text.map(str::to_owned).unwrap_or_default()
}

/// A page's table as a browser lists it: a cell is named by the text in it,
/// which is listed below it once more, and the rows are in groups.
fn page() -> RawElement {
    let text = |text: &str| leaf(Role::Text, text, NONE);
    let cell = |name: &str| node(Role::Other, name, NONE, vec![text(name)]);
    let row = |name: &str, cells| node(Role::ListItem, name, NONE, cells);
    let link = leaf(Role::Link, "Edit", PRESS);
    let edit = node(Role::Other, "Edit", NONE, vec![link]);
    let empty = holds(Role::Other, Vec::new());
    let head = row("Fruit Pieces", vec![cell("Fruit"), cell("Pieces"), empty]);
    let apple = row("Apple 3 Edit", vec![cell("Apple"), cell("3"), edit]);
    let groups = vec![
        holds(Role::Group, vec![head]),
        holds(Role::Group, vec![apple]),
    ];
    node(Role::Table, "Stock", NONE, groups)
}

#[test]
fn a_table_of_a_page_has_a_line_for_its_header_and_one_for_each_row() {
    assert_eq!(
        printed(page()),
        " #2 table \"Stock\"\n  \
         #4 listitem: #5 \"Fruit\" | #7 \"Pieces\" | -\n  \
         #11 listitem: #12 \"Apple\" | #14 \"3\" | #17 link \"Edit\" click\n"
    );
}

#[test]
fn a_grid_whose_cells_have_values_prints_those_and_not_the_names_its_app_gave() {
    // As Windows Forms names them: the row and the column in every cell.
    let cell = |name: &str, value: &str| {
        let mut cell = leaf(Role::TextField, name, EDIT);
        cell.value = Some(value.to_owned());
        cell
    };
    let mut done = leaf(Role::CheckBox, "Done Row 0", PRESS);
    done.state.checked = Some(true);
    let head = ["", "Fruit", "Pieces", "Done"].map(|name| leaf(Role::Other, name, PRESS));
    let cells = vec![
        leaf(Role::Other, "", PRESS),
        cell("Fruit Row 0", "Apple"),
        cell("Pieces Row 0", ""),
        done,
    ];
    let mut row = node(Role::Other, "Row 0", PRESS, cells);
    row.state.selected = Some(true);
    let rows = vec![node(Role::Other, "Top Row", NONE, head.to_vec()), row];
    let grid = node(Role::Table, "DataGridView", NONE, rows);
    assert_eq!(
        printed(grid),
        " #2 table \"DataGridView\"\n  \
         #3 other \"Top Row\": #4 \"\" click | #5 \"Fruit\" click | #6 \"Pieces\" click | #7 \
         \"Done\" click\n  \
         #8 other \"Row 0\" selected click: #9 \"\" click | #10 field =\"Apple\" set focus | \
         #11 field =\"\" set focus | #12 checkbox \"Done Row 0\" \
         checked click\n"
    );
}

#[test]
fn a_grid_whose_rows_are_named_after_a_type_shows_the_texts_in_its_cells() {
    // As WPF does: a cell says nothing, and the text is a text in it.
    let select = Capabilities {
        select: true,
        ..PRESS
    };
    let cell = |text: &str| node(Role::Other, "", select, vec![leaf(Role::Text, text, NONE)]);
    let heads = ["Fruit", "Pieces"].map(|name| leaf(Role::Other, name, PRESS));
    let row = |cells| node(Role::ListItem, "Shop.Order", select, cells);
    let rows = vec![
        holds(Role::Other, heads.to_vec()),
        row(vec![cell("Apple"), cell("3")]),
        row(vec![cell("Pear"), cell("5")]),
    ];
    assert_eq!(
        printed(node(Role::Table, "", NONE, rows)),
        " row #4 \"Fruit\" click | #5 \"Pieces\" click\n \
         #6 listitem \"Shop.Order\" click select: #7 \"Apple\" click select | #9 \"3\" click \
         select\n \
         #11 listitem \"Shop.Order\" click select: #12 \"Pear\" click select | #14 \"5\" click \
         select\n",
        "the table itself says nothing here"
    );
}

#[test]
fn cells_listed_alone_are_told_by_the_height_they_are_at() {
    let at = |name: &str, x, y| {
        let mut cell = leaf(Role::Other, name, NONE);
        cell.bounds = Some(Bounds {
            x,
            y,
            width: 80,
            height: 20,
        });
        cell
    };
    let cells = vec![
        at("Fruit", 0, 0),
        at("Pieces", 80, 0),
        at("Apple", 0, 20),
        at("3", 80, 20),
    ];
    let table = node(Role::Table, "Stock", NONE, cells.clone());
    assert_eq!(
        printed(table),
        " #2 table \"Stock\"\n  row #3 \"Fruit\" | #4 \"Pieces\"\n  row #5 \"Apple\" | #6 \"3\"\n"
    );
    // With one of them off the screen nothing says whose neighbour it is.
    let mut some = cells;
    some[3].bounds = None;
    let flat = printed(node(Role::Table, "Stock", NONE, some));
    assert_eq!(flat.lines().count(), 5, "{flat}");
}

#[test]
fn what_lays_a_page_out_and_what_a_search_found_is_listed_as_before() {
    // Seven links in one cell.
    let links = (0..7).map(|_| leaf(Role::Link, "x", PRESS)).collect();
    let side = holds(Role::Other, links);
    let row = holds(Role::Other, vec![side, leaf(Role::Text, "y", NONE)]);
    let layout = printed(node(Role::Table, "", NONE, vec![row]));
    assert_eq!(layout.lines().count(), 8, "{layout}");
    // A table in a table.
    let around = holds(Role::Other, vec![page(), leaf(Role::Text, "y", NONE)]);
    let nested = printed(node(Role::Table, "Page", NONE, vec![around]));
    assert!(
        nested.contains("#6 listitem: #7 \"Fruit\"") || nested.contains(": #"),
        "{nested}"
    );
    assert!(nested.contains("#2 table \"Page\"\n"), "{nested}");
    for filter in [
        Filter {
            text: Some("apple".to_owned()),
            ..Filter::default()
        },
        Filter {
            interactive: true,
            ..Filter::default()
        },
    ] {
        let found = look(page(), &filter);
        assert!(!found.contains(" | "), "{found}");
    }
}

#[test]
fn a_part_of_a_table_that_the_cap_leaves_is_told_by_its_rows_too() {
    let snapshot = Snapshot::from_tree(page());
    let within = Filter {
        subtree: Some(9),
        ..Filter::default()
    };
    let view = snapshot.view(&within, &Limits::default()).unwrap();
    assert_eq!(
        view.to_text(),
        "#9 group\n #10 listitem: #11 \"Apple\" | #13 \"3\" | #16 link \"Edit\" click\n"
    );
}

#[test]
fn a_cell_whose_name_differs_from_the_text_in_it_shows_the_text() {
    let cell =
        |role, name: &str, text: &str| node(role, name, NONE, vec![leaf(Role::Text, text, NONE)]);
    let row = |cells| node(Role::ListItem, "", NONE, cells);
    let table = node(
        Role::Table,
        "Jobs",
        NONE,
        vec![
            row(vec![
                cell(Role::Other, "Job", "Job"),
                cell(Role::Other, "State", "State"),
            ]),
            row(vec![
                cell(Role::Other, "Backup", "Backup"),
                cell(Role::Other, "Status", "Failed"),
            ]),
            row(vec![
                cell(Role::Other, "Upload", "Upload"),
                cell(Role::Heading, "Status", "Done"),
            ]),
        ],
    );
    let text = printed(table);
    assert!(text.contains("\"Failed\""), "{text}");
    assert!(text.contains("\"Done\""), "{text}");
}
