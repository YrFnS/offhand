//! Whether all that a read lists of a row of a table is of one row, the one
//! that its handles act on, in a table that is sorted again and again while
//! it is read, on a desktop of offhand's own. Ignored by default; run by hand
//! with
//! `cargo test -p offhand-windows --test own_table_sorted -- --ignored --nocapture`.
//!
//! The window is one of Windows Forms that Windows PowerShell makes: a table
//! of 500 rows, and a timer that sorts it by its first column, down and up
//! in turn, and counts the sorts in a label. Nothing posts input, and
//! nothing of it comes to the person's desktop.
//!
//! Nothing in that table has a runtime id, and a row and a cell are named by
//! their place. A read asks the window twice, for its tree and for what its
//! elements hold, and after a sort between the two every name is where it
//! was while every row is another (`tree/joined.rs`).
//!
//! Three things are counted, and none can come out right or wrong by the
//! moment of a sort:
//!
//! - The app never changes what a cell holds: a sort moves the cell, so its
//!   name changes and its text does not. Each cell of the sample is asked
//!   through its handle what it holds, and that text is held against the
//!   text the read listed. No two cells hold one text.
//! - A row and the cells listed below it are asked through their handles
//!   for their names, which say at which place each is now. They are of one
//!   row when all say one place. The label is asked before and after, and
//!   the row is left out when the table was sorted meanwhile.
//! - The app never moves the focus: one cell keeps it through every sort.
//!   Each element that is listed as the focused one is asked through its
//!   handle whether it is, and each of the sample that is listed as not
//!   focused whether it is not.
//!
//! A read counts as one with a sort inside when the label, which is read
//! with the tree, counts an odd number of sorts and the second answer has
//! the table sorted upwards, or the reverse.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_forms;

use std::time::Duration;

use offhand_core::config::Limits;
use offhand_core::platform::{Platform, RawElement};
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::all;

/// How often the window is read.
const READS: usize = 32;

/// Of how many rows one is asked through its handles.
const EVERY: usize = 12;

const WINDOW: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    $form = New-Object Windows.Forms.Form -Property @{ Text='stand-in'; Width=520; Height=440 }; \
    $label = New-Object Windows.Forms.Label -Property @{ \
        Text='Sorted 0'; Left=8; Top=10; Width=200 }; \
    $table = New-Object Windows.Forms.DataGridView -Property @{ \
        Left=8; Top=40; Width=480; Height=340; AllowUserToAddRows=$false }; \
    foreach ($name in 'City', 'Note', 'Kind') { [void]$table.Columns.Add($name, $name) }; \
    foreach ($n in 1..500) { [void]$table.Rows.Add('City ' + $n, 'Note ' + $n, 'Kind ' + $n) }; \
    $timer = New-Object Windows.Forms.Timer -Property @{ Interval=1500 }; \
    $timer.Add_Tick({ $form.Tag = 1 + $form.Tag; \
        $way = if ($form.Tag % 2) { 'Descending' } else { 'Ascending' }; \
        $table.Sort($table.Columns[0], $way); $label.Text = 'Sorted ' + $form.Tag }); \
    $form.Controls.AddRange(@($label, $table)); $timer.Start(); \
    [Windows.Forms.Application]::Run($form)";

/// Whether `element` is a cell of the table: named by its column and its
/// place, and with its text.
fn is_cell(element: &RawElement) -> bool {
    let columns = ["City ", "Note ", "Kind "];
    let of_column = |text: &str| columns.iter().any(|column| text.starts_with(column));
    element.name.contains(" Row ") && element.value.as_deref().is_some_and(of_column)
}

/// The place that the name of a row or of a cell says: 7 for "Row 7" and
/// for "City Row 7".
fn place(name: &str) -> Option<u32> {
    name.rsplit_once("Row ")?.1.parse().ok()
}

/// How many sorts the label with this name counts.
fn sorts(name: &str) -> Option<u32> {
    name.strip_prefix("Sorted ")?.parse().ok()
}

/// What the test counts over all its reads.
#[derive(Debug, Default)]
struct Counted {
    /// Reads with a sort between their two answers.
    inside: usize,
    /// Cells asked for their text, and those that hold another than listed.
    cells: usize,
    other_text: usize,
    /// Rows asked with no sort meanwhile, those of them in a read with a
    /// sort inside, and those listed over the cells of another row.
    rows: usize,
    rows_inside: usize,
    two_rows: usize,
    /// Elements listed as focused that were asked, those of them in a read
    /// with a sort inside, and the elements whose handle says another than
    /// was listed of whether it is focused.
    focused: usize,
    focused_inside: usize,
    other_focus: usize,
    /// Rows left out for a sort meanwhile, and elements that did not answer.
    left_out: usize,
    gone: usize,
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn all_that_a_read_lists_of_a_row_is_of_the_row_that_its_handles_act_on() {
    let wait = Duration::from_millis(Limits::default().request_millis.into());
    let mut platform = WindowsPlatform::on_own_desktop(wait)
        .expect("Windows makes a desktop and UI Automation starts");
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let job = Job::new();
    let arguments = format!("-NoProfile -Sta -Command \"{WINDOW}\"");
    start(&job, &desktop, &own_forms::shell(), &arguments).expect("the stand-in starts");
    let window = own_forms::listed(&mut platform, "stand-in");
    let mut counted = Counted::default();
    for read in 0..READS {
        let root = platform.snapshot(window).expect("the window is read");
        let elements = all(&root);
        let label = elements
            .iter()
            .find(|element| sorts(&element.name).is_some());
        let label = label.expect("the label is listed");
        let then = sorts(&label.name).expect("it counts the sorts");
        let top = elements.iter().find(|cell| cell.name == "City Row 0");
        let down = top.expect("the table is listed").value.as_deref() == Some("City 99");
        let inside = down != (then % 2 == 1);
        counted.inside += usize::from(inside);
        let mut now = |element: &RawElement| platform.element(element.handle).ok();

        for listed in elements.iter().filter(|element| element.state.focused) {
            counted.focused += 1;
            counted.focused_inside += usize::from(inside);
            let said = now(listed).is_some_and(|now| now.state.focused);
            counted.other_focus += usize::from(!said);
        }

        let rows = elements.iter().filter(|row| row.name.starts_with("Row "));
        for row in rows.filter(|row| !row.children.is_empty()).step_by(EVERY) {
            let before = now(label).map(|label| label.name);
            let Some(row_now) = now(row) else {
                counted.gone += 1;
                continue;
            };
            let mut places = vec![place(&row_now.name)];
            for part in &row.children {
                let Some(part_now) = now(part) else {
                    counted.gone += 1;
                    continue;
                };
                places.extend(place(&part_now.name).map(Some));
                counted.other_focus += usize::from(part_now.state.focused && !part.state.focused);
                if is_cell(part) {
                    counted.cells += 1;
                    counted.other_text += usize::from(part_now.value != part.value);
                }
            }
            if before.is_none() || before != now(label).map(|label| label.name) {
                counted.left_out += 1;
                continue;
            }
            counted.rows += 1;
            counted.rows_inside += usize::from(inside);
            if places.iter().any(|place| *place != places[0]) {
                counted.two_rows += 1;
                if counted.two_rows <= 3 {
                    let listed: Vec<_> = row.children.iter().map(|part| &part.name).collect();
                    println!(
                        "RAN: read {read} listed {:?} over {listed:?}, whose handles are now at \
                         the places {places:?}",
                        row.name
                    );
                }
            }
        }
    }
    drop(job);
    println!(
        "RAN: {READS} reads, of which {} had a sort inside",
        counted.inside
    );
    println!(
        "RAN: {} cells asked through their handles, {} listed with the text of another cell",
        counted.cells, counted.other_text
    );
    println!(
        "RAN: {} rows asked through their handles and those of their cells, {} of them in a \
         read with a sort inside; {} rows were listed over the cells of another row",
        counted.rows, counted.rows_inside, counted.two_rows
    );
    println!(
        "RAN: {} elements listed as focused were asked, {} of them in a read with a sort \
         inside; the handles of {} elements say another than was listed of the focus",
        counted.focused, counted.focused_inside, counted.other_focus
    );
    println!(
        "RAN: left out for a sort meanwhile: {} rows; did not answer: {}",
        counted.left_out, counted.gone
    );
    if counted.focused_inside == 0 {
        println!("NOT VERIFIED: no element was listed as focused in a read with a sort inside");
    }
    assert!(counted.inside > 0, "no sort came inside a read");
    assert!(
        counted.rows_inside > 0,
        "no row of a read with a sort inside was asked"
    );
    assert!(
        counted.cells >= READS * 60,
        "too few cells answered: {counted:?}"
    );
    assert!(
        counted.gone * 20 <= counted.cells,
        "too many did not answer: {counted:?}"
    );
    assert_eq!(
        counted.other_text, 0,
        "a handle is of another cell than its text"
    );
    assert_eq!(
        counted.two_rows, 0,
        "a row is listed over the cells of another row"
    );
    assert_eq!(
        counted.other_focus, 0,
        "another element is focused than the one listed so"
    );
}
