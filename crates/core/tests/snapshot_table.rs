//! How a table prints is a contract too: a line for each row. Changing the
//! golden file is a breaking change.

use offhand_core::config::Limits;
use offhand_core::perception::{Filter, Role, Snapshot};
use offhand_core::platform::{ElementHandle, RawElement};

fn node(role: Role, name: &str, children: Vec<RawElement>) -> RawElement {
    let mut node = RawElement::new(ElementHandle(0), role, name);
    node.children = children;
    node
}

fn cell(name: &str) -> RawElement {
    node(Role::Other, name, Vec::new())
}

#[test]
fn a_table_is_the_golden_file() {
    let mut edit = node(Role::Link, "Edit", Vec::new());
    edit.capabilities.press = true;
    let mut pieces = node(Role::TextField, "Pieces Row 1", Vec::new());
    pieces.value = Some("3".to_owned());
    pieces.capabilities.set_value = true;
    let head = vec![cell("Fruit"), cell("Pieces"), cell("")];
    let apple = vec![cell("Apple"), pieces, node(Role::Other, "", vec![edit])];
    let pear = vec![cell("Pear"), cell("5"), cell("")];
    let mut chosen = node(Role::ListItem, "Row 1", apple);
    chosen.state.selected = Some(true);
    chosen.capabilities.select = true;
    let rows = vec![
        node(Role::Other, "", head),
        chosen,
        node(Role::ListItem, "Pear 5", pear),
    ];
    let mut table = node(Role::Table, "Stock", rows);
    table.capabilities.scroll = true;
    let window = node(Role::Window, "Shop", vec![table, cell("2 kinds")]);
    let snapshot = Snapshot::from_tree(window);
    let view = snapshot.view(&Filter::default(), &Limits::default());
    let golden = include_str!("golden/snapshot_table.txt").replace("\r\n", "\n");
    assert_eq!(view.expect("no subtree is named").to_text(), golden);
}
