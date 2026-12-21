//! A test of `single` and of the tree against a live window: a row of a
//! list in report mode holds the text of its columns, in a snapshot and
//! read alone, and both read the same.
//!
//! It is ignored by default; run it by hand with
//! `cargo test -p offhand-windows --lib tree::single_tests -- --ignored --nocapture`.
//! It opens System Information, by its English name, on a desktop of its
//! own, so nothing shows on the person's desktop, and the app ends with
//! the test.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::perception::Role;
use offhand_core::platform::{OpenTarget, Platform, RawElement};

use crate::WindowsPlatform;

/// The rows below `node`, in tree order.
fn rows<'a>(node: &'a RawElement, found: &mut Vec<&'a RawElement>) {
    if node.role == Role::ListItem {
        found.push(node);
    }
    for child in &node.children {
        rows(child, found);
    }
}

#[test]
#[ignore = "opens System Information, by its English name, on a desktop of its own"]
fn a_row_of_a_report_list_holds_its_columns_in_a_snapshot_and_alone() {
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let app = OpenTarget::App("System Information".to_owned());
    platform.open(&app, 10).expect("the app starts");

    // The app fills its list a moment after its window opens.
    let deadline = Instant::now() + Duration::from_secs(20);
    let root = loop {
        let windows = platform
            .windows()
            .expect("the desktop's windows are listed");
        let root = windows
            .first()
            .and_then(|window| platform.snapshot(window.handle).ok());
        let mut found = Vec::new();
        if let Some(root) = &root {
            rows(root, &mut found);
        }
        if found.len() > 1 {
            break root.expect("it has rows");
        }
        assert!(Instant::now() < deadline, "the list fills with rows");
        sleep(Duration::from_millis(250));
    };
    let mut found = Vec::new();
    rows(&root, &mut found);

    // The header of the second column, a colon, then the cell. A row whose
    // second cell is empty holds nothing, and the list has one such.
    let columns = |row: &RawElement| row.value.as_deref().is_some_and(|held| held.contains(": "));
    assert!(columns(found[0]), "the first row: {:?}", found[0]);
    for row in &found {
        let alone = platform.element(row.handle).expect("the row reads alone");
        assert_eq!(alone.value, row.value, "{:?} read alone", row.name);
    }
    println!(
        "RAN: {} rows, {} of them with their columns, each the same in the snapshot and alone; \
         the first: {:?} holds {:?}",
        found.len(),
        found.iter().filter(|row| columns(row)).count(),
        found[0].name,
        found[0].value
    );
}
