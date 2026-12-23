//! A WPF window that Windows PowerShell makes on a desktop of offhand's
//! own, in a job that ends with the test, for the tests that need a control
//! the system's own do not have. Nothing of it comes to the person's
//! desktop.

use std::path::PathBuf;

use offhand_core::platform::{Platform, WindowHandle};
use offhand_windows::WindowsPlatform;

use crate::own_browser_edge::{Job, start};
use crate::own_desk::wait_for;

/// Shows a window whose content `script` puts into `$panel`, and gives its
/// handle. `script` holds no double quote: it is one argument in quotes.
pub fn show(platform: &mut WindowsPlatform, job: &Job, script: &str) -> WindowHandle {
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
    let shell = PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let window = "$window = New-Object Windows.Window \
                  -Property @{ Title='stand-in'; Width=500; Height=500 }; \
                  $panel = New-Object Windows.Controls.StackPanel; $window.Content = $panel;";
    let arguments = format!(
        "-NoProfile -Sta -Command \"Add-Type -AssemblyName PresentationFramework; {window} \
         {script}; [void]$window.ShowDialog()\""
    );
    start(job, &desktop, &shell, &arguments).expect("the stand-in starts");
    // PowerShell takes long to start on a busy machine.
    let shown = (0..3).find_map(|_| {
        wait_for(|| {
            let windows = platform.windows().expect("the desktop's windows");
            let found = windows.into_iter().find(|w| w.title == "stand-in");
            found.map(|window| window.handle)
        })
    });
    shown.expect("the stand-in shows its window")
}
