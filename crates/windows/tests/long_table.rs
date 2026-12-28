//! A table too long for one request in the usual time, on the person's
//! desktop: at the default limits its window is read (issue 160). Ignored by
//! default; run by hand with
//! `cargo test -p offhand-windows --test long_table -- --ignored --nocapture`.
//!
//! Windows PowerShell makes the window, on the desktop the test runs on, and
//! is stopped when the test ends. The window is read and nothing more: no
//! input is posted, and nothing in it is pressed or changed.

#![cfg(windows)]

#[allow(dead_code)]
mod common;

use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::{all, wait_for, windows};
use offhand_core::config::Limits;
use offhand_core::platform::Platform;
use offhand_windows::WindowsPlatform;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// A table of Windows Forms with 500 rows of three cells, each with a text.
const SCRIPT: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    $form = New-Object Windows.Forms.Form -Property @{ \
        Text='offhand long table'; Width=500; Height=400 }; \
    $table = New-Object Windows.Forms.DataGridView -Property @{ \
        Dock='Fill'; AllowUserToAddRows=$false }; \
    foreach ($name in 'City', 'Note', 'Kind') { [void]$table.Columns.Add($name, $name) }; \
    foreach ($n in 1..500) { [void]$table.Rows.Add('City ' + $n, 'Note ' + $n, 'Kind ' + $n) }; \
    $form.Controls.Add($table); [Windows.Forms.Application]::Run($form)";

/// The process that shows the window, stopped when the test ends.
struct Shown(Child);

impl Drop for Shown {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

#[test]
#[ignore = "starts Windows PowerShell with a window on the real desktop"]
fn a_table_of_500_rows_is_read_at_the_default_limits() {
    let millis = Limits::default().request_millis;
    let mut platform = WindowsPlatform::new(Duration::from_millis(millis.into()))
        .expect("UI Automation starts on a desktop");
    let before: Vec<_> = windows(&mut platform).iter().map(|w| w.handle).collect();
    let shown = Command::new("powershell.exe")
        .args(["-NoProfile", "-Sta", "-Command", SCRIPT])
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .spawn()
        .expect("Windows ships PowerShell");
    let shown = Shown(shown);
    // The rows are in the table before the window is shown.
    let window = (0..3).find_map(|_| {
        wait_for(|| {
            let mut listed = windows(&mut platform).into_iter();
            let new =
                listed.find(|w| w.title == "offhand long table" && !before.contains(&w.handle));
            new.map(|window| window.handle)
        })
    });
    let window = window.expect("the table shows its window");

    let started = Instant::now();
    let root = platform.snapshot(window);
    let took = started.elapsed();
    let root = root.unwrap_or_else(|error| panic!("not read after {took:?}: {error:?}"));
    let elements = all(&root);
    let holds = |text: &str| elements.iter().any(|e| e.value.as_deref() == Some(text));
    assert!(holds("City 1"), "the first cell has its text");
    // Windows Forms names a row by its number, from 0, in the person's language.
    let last = elements.iter().any(|e| e.name.ends_with("499"));
    assert!(last, "the last row is listed");
    let cell = |text: &str| {
        ["City ", "Note ", "Kind "]
            .iter()
            .any(|of| text.starts_with(of))
    };
    let read = elements
        .iter()
        .filter(|e| e.value.as_deref().is_some_and(cell));
    let unread = elements.iter().filter(|e| e.state.columns_unread).count();
    println!(
        "RAN: read in {took:?} at {millis} ms a request, {} elements, {} of 1500 cells with \
         their text, {unread} elements that say theirs was not read",
        elements.len(),
        read.count()
    );
    drop(shown);
}
