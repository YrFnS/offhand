//! Whether the text a read lists of a cell is the text of what the cell's
//! handle acts on, in a table that is sorted again and again while it is
//! read, on a desktop of offhand's own. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_table_sorted -- --ignored --nocapture`.
//!
//! The window is one of Windows Forms that Windows PowerShell makes: a table
//! of 500 rows, and a timer that sorts it by its first column, down and up
//! in turn, and counts the sorts in a label. Nothing posts input, and
//! nothing of it comes to the person's desktop.
//!
//! Nothing in that table has a runtime id, and a cell is named by its place.
//! A read asks the window twice, for its tree and for what its elements
//! hold, and after a sort between the two every name is where it was while
//! every cell is another (`tree/joined.rs`).
//!
//! The count cannot come out right or wrong by the moment of a sort. The
//! app never changes what a cell holds: a sort moves the cell, so its name
//! changes and its text does not. So each cell of the sample is asked
//! through its handle what it holds, and that text alone is held against the
//! text the read listed. It is the same whenever the next sort comes, and it
//! is the same only when the handle is that cell's, since no two cells hold
//! one text.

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

/// Of how many cells one is asked through its handle.
const EVERY: usize = 36;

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

/// Whether the table was sorted while `root` was read: the label, which is
/// read with the tree, counts an odd number of sorts when the table is
/// sorted downwards, and "City 99" is on top then, which is read with what
/// the elements hold.
fn sorted_meanwhile(root: &RawElement) -> Option<bool> {
    let elements = all(root);
    let sorts = elements.iter().find_map(|element| {
        let sorts = element.name.strip_prefix("Sorted ")?;
        sorts.parse::<u32>().ok()
    })?;
    let top = elements.iter().find(|cell| cell.name == "City Row 0")?;
    let down = top.value.as_deref()? == "City 99";
    Some(down != (sorts % 2 == 1))
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn the_text_a_read_lists_of_a_cell_is_the_text_of_what_its_handle_acts_on() {
    let wait = Duration::from_millis(Limits::default().request_millis.into());
    let mut platform = WindowsPlatform::on_own_desktop(wait)
        .expect("Windows makes a desktop and UI Automation starts");
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let job = Job::new();
    let arguments = format!("-NoProfile -Sta -Command \"{WINDOW}\"");
    start(&job, &desktop, &own_forms::shell(), &arguments).expect("the stand-in starts");
    let window = own_forms::listed(&mut platform, "stand-in");
    let (mut asked, mut other, mut gone, mut meanwhile) = (0, 0, 0, 0);
    let mut reads_with_other = 0;
    for read in 0..READS {
        let root = platform.snapshot(window).expect("the window is read");
        meanwhile += usize::from(sorted_meanwhile(&root) == Some(true));
        let elements = all(&root);
        let cells = elements.iter().filter(|element| is_cell(element));
        let before = other;
        for cell in cells.step_by(EVERY) {
            let Ok(now) = platform.element(cell.handle) else {
                gone += 1;
                continue;
            };
            asked += 1;
            if now.value != cell.value {
                other += 1;
                if other <= 3 {
                    let listed = (&cell.name, &cell.value);
                    println!(
                        "RAN: read {read} listed {listed:?} for the handle of {:?}",
                        now.value
                    );
                }
            }
        }
        reads_with_other += usize::from(other > before);
    }
    println!(
        "RAN: {READS} reads, of which the table was sorted during {meanwhile}; {asked} cells \
         asked through their handles, {gone} that did not answer"
    );
    println!(
        "RAN: {other} cells in {reads_with_other} reads were listed with the text of another \
         cell than the one their handle acts on"
    );
    drop(job);
    assert!(asked >= READS * 20, "too few cells answered: {asked}");
    assert_eq!(other, 0, "a handle is of another cell than its text");
}
