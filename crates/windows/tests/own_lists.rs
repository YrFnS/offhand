//! The lists of options and the fields of a Windows Forms window, on a
//! desktop of offhand's own. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_lists -- --ignored --nocapture`.
//!
//! The stand-in is a window that Windows PowerShell makes, in a job that
//! ends with the test. Nothing comes to the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;

use std::path::PathBuf;
use std::time::Duration;

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::{find, wait_for};

/// Lists with their options and one that gets them when it opens, a field
/// and a password, and a label that notes what the app hears of the lists.
const SCRIPT: &str = "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; STYLES \
    $form = New-Object Windows.Forms.Form; $form.Text = 'stand-in'; \
    $form.ClientSize = New-Object Drawing.Size 340, 480; $y = 10; \
    $told = New-Object Windows.Forms.Label; $told.Text = 'heard:'; \
    $told.SetBounds(10, 340, 320, 130); $form.Controls.Add($told); \
    foreach ($made in @(@('Fruit', 'DropDownList'), @('Tree', 'DropDown'), \
        @('Late', 'DropDownList'))) { \
      $list = New-Object Windows.Forms.ComboBox; $list.AccessibleName = $made[0]; \
      $list.DropDownStyle = $made[1]; $list.SetBounds(20, $y, 260, 24); $y += 40; \
      if ($made[0] -ne 'Late') { $list.Items.AddRange([object[]]('Apples', 'Pears', 'Plums')) } \
      $list.Add_DropDown({ param($of) $told.Text += ' ' + $of.AccessibleName + '=opened'; \
        if ($of.Items.Count -eq 0) { $of.Items.AddRange([object[]]('Apples', 'Pears', 'Plums')) } }); \
      $list.Add_DropDownClosed({ param($of) $told.Text += ' ' + $of.AccessibleName + '=closed' }); \
      $list.Add_SelectedIndexChanged({ param($of) \
        $told.Text += ' ' + $of.AccessibleName + '=' + $of.Text }); \
      $form.Controls.Add($list) }; \
    foreach ($name in 'Note', 'Secret') { \
      $field = New-Object Windows.Forms.TextBox; $field.AccessibleName = $name; \
      $field.Text = 'Row 12'; $field.UseSystemPasswordChar = $name -eq 'Secret'; \
      $field.SetBounds(20, $y, 260, 24); $y += 40; $form.Controls.Add($field) }; \
    [Windows.Forms.Application]::Run($form)";

struct Form {
    platform: WindowsPlatform,
    window: WindowHandle,
    _job: Job,
}

impl Form {
    fn start(styles: bool) -> Self {
        let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(3))
            .expect("Windows makes a desktop and UI Automation starts");
        let desktop = platform.own_desktop().expect("it has one").to_owned();
        let job = Job::new();
        let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
        let shell = PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let on = "[Windows.Forms.Application]::EnableVisualStyles();";
        let script = SCRIPT.replace("STYLES", if styles { on } else { "" });
        let arguments = format!("-NoProfile -Sta -Command \"{script}\"");
        start(&job, &desktop, &shell, &arguments).expect("the stand-in starts");
        let mut shown = || {
            let windows = platform.windows().expect("the desktop's windows");
            let found = windows.into_iter().find(|w| w.title == "stand-in");
            found.map(|window| window.handle)
        };
        let window = (0..3).find_map(|_| wait_for(&mut shown));
        Self {
            window: window.expect("the stand-in shows its window"),
            platform,
            _job: job,
        }
    }

    fn read(&mut self) -> RawElement {
        let read = self.platform.snapshot(self.window);
        read.expect("the window is read")
    }

    fn act(&mut self, (role, name): (Role, &str), action: &ElementAction) -> Result<(), String> {
        let element = find(&self.read(), role, name).handle;
        let done = self.platform.act(element, action);
        done.map_err(|error| error.message)
    }

    fn set(&mut self, on: (Role, &str), text: &str) -> Result<(), String> {
        self.act(on, &ElementAction::SetValue(text.to_owned()))
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_field_is_emptied() {
    let note = (Role::TextField, "Note");
    let mut form = Form::start(false);
    assert_eq!(form.set(note, ""), Ok(()));
    assert_eq!(
        find(&form.read(), note.0, note.1).value.as_deref(),
        Some("")
    );
}
