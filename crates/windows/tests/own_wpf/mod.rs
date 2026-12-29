//! A WPF window that Windows PowerShell makes on a desktop of offhand's
//! own, in a job that ends with the test, for the tests that need a control
//! the system's own do not have. Nothing of it comes to the person's
//! desktop.

use std::path::{Path, PathBuf};
use std::time::Instant;

use offhand_core::platform::{Platform, WindowHandle};
use offhand_windows::WindowsPlatform;

use crate::own_browser_edge::{Job, start};
use crate::own_desk::{runs, wait_for};

/// Windows PowerShell, whose WPF is that of the .NET Framework.
#[allow(dead_code)]
pub fn powershell() -> PathBuf {
    let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
    PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe")
}

/// PowerShell 7, where it is installed, whose WPF is that of .NET.
#[allow(dead_code)]
pub fn powershell_7() -> Option<PathBuf> {
    let programs = std::env::var_os("ProgramFiles")?;
    let shell = PathBuf::from(programs).join("PowerShell/7/pwsh.exe");
    shell.exists().then_some(shell)
}

/// Three text fields for `show`.
#[allow(dead_code)]
pub const FIELDS: &str = "foreach ($name in 'First', 'Second', 'Third') { \
    $field = New-Object Windows.Controls.TextBox; \
    [Windows.Automation.AutomationProperties]::SetName($field, $name); \
    [void]$panel.Children.Add($field) }";

/// Shows a window whose content `script` puts into `$panel`, and gives its
/// handle. `script` holds no double quote: it is one argument in quotes.
#[allow(dead_code)]
pub fn show(platform: &mut WindowsPlatform, job: &Job, script: &str) -> WindowHandle {
    show_in(platform, job, &powershell(), script)
}

/// `show`, by the PowerShell at `shell`.
pub fn show_in(
    platform: &mut WindowsPlatform,
    job: &Job,
    shell: &Path,
    script: &str,
) -> WindowHandle {
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let window = "$window = New-Object Windows.Window \
                  -Property @{ Title='stand-in'; Width=500; Height=500 }; \
                  $panel = New-Object Windows.Controls.StackPanel; $window.Content = $panel;";
    let arguments = format!(
        "-NoProfile -Sta -Command \"Add-Type -AssemblyName PresentationFramework; {window} \
         {script}; [void]$window.ShowDialog()\""
    );
    let began = Instant::now();
    let process = start(job, &desktop, shell, &arguments).expect("the stand-in starts");
    // The first WPF window a computer shows takes long: on GitHub's runner
    // from 3 seconds to more than the 30 that this waited before (issue 389).
    let shown = (0..12).find_map(|_| {
        wait_for(|| {
            let windows = platform.windows().expect("the desktop's windows");
            let found = windows.into_iter().find(|w| w.title == "stand-in");
            found.map(|window| window.handle)
        })
    });
    let took = began.elapsed();
    let Some(shown) = shown else {
        let runs = runs(process);
        panic!("the stand-in shows no window in {took:.2?}; its process still runs: {runs}");
    };
    println!("RAN: the stand-in's window was listed {took:.2?} after its start");
    shown
}
