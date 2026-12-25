//! What a table of Windows Forms holds in an app that keeps the
//! accessibility of a .NET Framework before 4.8, as Windows PowerShell does,
//! on a desktop of offhand's own. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_forms_table -- --ignored --nocapture`.
//!
//! Windows PowerShell makes the window, in a job that ends with the test.
//! Nothing of it comes to the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;

use std::path::PathBuf;
use std::time::Duration;

use offhand_core::platform::{Platform, RawElement};
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::{all, wait_for};

const SCRIPT: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    $form = New-Object Windows.Forms.Form -Property @{ Text='stand-in'; Width=500; Height=400 }; \
    $table = New-Object Windows.Forms.DataGridView -Property @{ Dock='Fill' }; \
    foreach ($name in 'City', 'Note') { [void]$table.Columns.Add($name, $name) }; \
    [void]$table.Rows.Add('Baghdad', 'made-up'); [void]$table.Rows.Add('Basra', $null); \
    $form.Controls.Add($table); [Windows.Forms.Application]::Run($form)";

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn the_cells_of_a_table_before_version_4_8_have_their_text() {
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(3))
        .expect("Windows makes a desktop and UI Automation starts");
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let job = Job::new();
    let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
    let shell = PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let arguments = format!("-NoProfile -Sta -Command \"{SCRIPT}\"");
    start(&job, &desktop, &shell, &arguments).expect("the stand-in starts");
    let window = (0..3).find_map(|_| {
        wait_for(|| {
            let windows = platform.windows().expect("the desktop's windows");
            let found = windows.into_iter().find(|w| w.title == "stand-in");
            found.map(|window| window.handle)
        })
    });
    let window = window.expect("the stand-in shows its window");
    let root = platform.snapshot(window).expect("the window is read");
    for element in all(&root) {
        println!("{:?} {:?}={:?}", element.role, element.name, element.value);
    }
    let holds = |text: &str| {
        let is = |element: &&RawElement| element.value.as_deref() == Some(text);
        all(&root).iter().any(is)
    };
    for text in ["Baghdad", "made-up", "Basra", "(null)"] {
        assert!(holds(text), "no cell holds {text:?}");
    }
}
