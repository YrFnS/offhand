//! Tables of a WPF window that Windows PowerShell makes on a desktop of
//! offhand's own, printed by their rows. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_tables -- --ignored --nocapture`.
//! Nothing comes to the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_wpf;

use std::time::Duration;

use offhand_core::config::Limits;
use offhand_core::perception::{Filter, Snapshot};
use offhand_windows::WindowsPlatform;
use own_browser_edge::Job;
use own_desk::{in_front, same_front, wait_for};

/// Two grids over one table, of WPF and of Windows Forms in a WPF window.
const GRIDS: &str = "$data = New-Object Data.DataTable; \
    [void]$data.Columns.Add('Fruit'); [void]$data.Columns.Add('Pieces'); \
    [void]$data.Rows.Add('Apple', '3'); [void]$data.Rows.Add('Pear', '5'); \
    $wpf = New-Object Windows.Controls.DataGrid -Property @{ IsReadOnly=$true; Height=120; \
        CanUserAddRows=$false; ItemsSource=$data.DefaultView }; \
    [Windows.Automation.AutomationProperties]::SetName($wpf, 'WPF'); \
    [void]$panel.Children.Add($wpf); \
    Add-Type -AssemblyName System.Windows.Forms, WindowsFormsIntegration; \
    $forms = New-Object Windows.Forms.DataGridView -Property @{ ReadOnly=$true; \
        AllowUserToAddRows=$false; DataSource=$data; AccessibleName='Forms' }; \
    $hosted = New-Object Windows.Forms.Integration.WindowsFormsHost -Property @{ Height=120 }; \
    $hosted.Child = $forms; [void]$panel.Children.Add($hosted)";

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_grid_prints_its_header_and_a_line_for_each_row() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let job = Job::new();
    let window = own_wpf::show(&mut platform, &job, GRIDS);
    let holds = |line: &str, texts: [&str; 2]| {
        let mut cells = line.split(" | ");
        texts.iter().all(|text| {
            let quoted = format!("\"{text}\"");
            cells.by_ref().any(|cell| cell.contains(&quoted))
        })
    };
    let mut shown = String::new();
    let read = wait_for(|| {
        let read = Snapshot::read(&mut platform, window).expect("the window is read");
        let view = read.view(&Filter::default(), &Limits::default());
        shown = view.expect("no subtree is named").to_text();
        let rows = |texts| shown.lines().filter(|line| holds(line, texts)).count();
        let all = [["Fruit", "Pieces"], ["Apple", "3"], ["Pear", "5"]];
        all.into_iter().all(|texts| rows(texts) == 2).then_some(())
    });
    println!("{shown}");
    assert!(
        read.is_some(),
        "a line of each grid for its header and for each row"
    );
    drop(job);
    drop(platform);
    same_front(front);
}
