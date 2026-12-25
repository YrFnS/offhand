//! What a radio button and a closed list of Windows Forms say of themselves,
//! on a desktop of offhand's own. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_forms_states -- --ignored --nocapture`.
//!
//! Windows PowerShell makes the window, and PowerShell 7 for the Windows
//! Forms of .NET, in a job that ends with the test. Nothing of it comes to
//! the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::{all, find, wait_for};

/// "Held" leaves it to its app to choose it, and the app does not.
const SCRIPT: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    $form = New-Object Windows.Forms.Form -Property @{ Text='stand-in'; Width=300; Height=300 }; \
    $top = 10; \
    foreach ($name in 'First', 'Held') { \
        $radio = New-Object Windows.Forms.RadioButton -Property @{ Text=$name; Top=$top }; \
        $radio.AutoCheck = $name -ne 'Held'; $form.Controls.Add($radio); $top += 40 }; \
    foreach ($style in 'DropDownList', 'DropDown') { \
        $list = New-Object Windows.Forms.ComboBox -Property @{ DropDownStyle=$style; Top=$top }; \
        $list.AccessibleName = $style; [void]$list.Items.Add('Pears'); $list.SelectedIndex = 0; \
        $form.Controls.Add($list); $top += 40 }; \
    [Windows.Forms.Application]::Run($form)";

fn chosen(platform: &mut WindowsPlatform, window: WindowHandle, name: &str) -> Option<bool> {
    let root = platform.snapshot(window).expect("the window is read");
    find(&root, Role::RadioButton, name).state.selected
}

fn states_are_told(shell: &Path) {
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(3))
        .expect("Windows makes a desktop and UI Automation starts");
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let job = Job::new();
    let arguments = format!("-NoProfile -Sta -Command \"{SCRIPT}\"");
    start(&job, &desktop, shell, &arguments).expect("the stand-in starts");
    let window = (0..3).find_map(|_| {
        wait_for(|| {
            let windows = platform.windows().expect("the desktop's windows");
            let found = windows.into_iter().find(|w| w.title == "stand-in");
            found.map(|window| window.handle)
        })
    });
    let window = window.expect("the stand-in shows its window");

    // Read twice, since an app can say another thing the second time.
    for time in 1..=2 {
        let root = platform.snapshot(window).expect("the window is read");
        for list in all(&root).into_iter().filter(|e| e.role == Role::ComboBox) {
            let again = platform.element(list.handle).expect("the list is read");
            println!("{time}: {:?} has {:?}", list.name, list.value);
            assert_eq!(
                list.value.as_deref(),
                Some("Pears"),
                "{time}: {:?}",
                list.name
            );
            assert_eq!(list.value, again.value, "{time}: {:?}", list.name);
        }
    }

    let mut select = |name: &str| {
        let root = platform.snapshot(window).expect("the window is read");
        let radio = find(&root, Role::RadioButton, name).handle;
        let done = platform.act(radio, &ElementAction::Select);
        (
            done.map_err(|e| e.message),
            chosen(&mut platform, window, name),
        )
    };
    assert_eq!(select("First"), (Ok(()), Some(true)));
    let (refused, held) = select("Held");
    assert_eq!(held, Some(false));
    let why = refused.expect_err("the app does not choose it");
    assert!(why.contains("did not choose"), "{why}");
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn with_the_windows_forms_of_net_framework() {
    let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
    let shell = "System32/WindowsPowerShell/v1.0/powershell.exe";
    states_are_told(&PathBuf::from(system).join(shell));
}

#[test]
#[ignore = "makes a desktop of its own and starts PowerShell 7 on it"]
fn with_the_windows_forms_of_net() {
    let mut ask = Command::new("pwsh");
    let asked = ask.args(["-NoProfile", "-Command", "$PSHOME"]).output();
    let home = asked.expect("PowerShell 7 is installed").stdout;
    states_are_told(&Path::new(String::from_utf8_lossy(&home).trim()).join("pwsh.exe"));
}
