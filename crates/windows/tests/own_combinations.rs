//! Ctrl+S on a desktop of offhand's own, in the menus of Windows Forms, the
//! older `MainMenu` and `MenuStrip`, and in a WPF window, and that no key after
//! it comes with Ctrl. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_combinations -- --ignored --nocapture`.
//!
//! Windows PowerShell makes the windows on that desktop, and nothing of them
//! comes to the person's.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_wpf;

use std::path::PathBuf;
use std::time::Duration;

use offhand_core::actions::{Key, Modifiers};
use offhand_core::perception::Role;
use offhand_core::platform::{Platform, Posted, RawElement, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::{all, in_front, same_front, wait_for};

/// A window with a field and a label that counts how often it was saved. Its
/// menu of the kind `KIND` has Save with the shortcut Ctrl+S. As a plain text
/// that shortcut would be taken for the name of the item.
const FORM: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    $form = New-Object Windows.Forms.Form -Property @{ Text='stand-in' }; \
    $said = New-Object Windows.Forms.Label -Property @{ Text='saved:'; Top=120 }; \
    $field = New-Object Windows.Forms.TextBox -Property @{ Top=60; AccessibleName='Field' }; \
    $form.Controls.AddRange(@($said, $field)); \
    $save = { $said.Text += ' once' }; \
    if ('KIND' -eq 'older') { \
        $item = New-Object Windows.Forms.MenuItem 'Save', $save, 'CtrlS'; \
        $file = New-Object Windows.Forms.MenuItem 'File', @($item); \
        $form.Menu = New-Object Windows.Forms.MainMenu (,@($file)) \
    } else { \
        $item = New-Object Windows.Forms.ToolStripMenuItem 'Save', $null, $save, \
            ([Windows.Forms.Keys]'Control, S'); \
        $file = New-Object Windows.Forms.ToolStripMenuItem 'File'; \
        [void]$file.DropDownItems.Add($item); \
        $strip = New-Object Windows.Forms.MenuStrip; [void]$strip.Items.Add($file); \
        $form.Controls.Add($strip); $form.MainMenuStrip = $strip }; \
    [void]$form.ShowDialog()";

/// The same of WPF, which hears the key on its window, with the modifiers.
const WPF: &str = "$said = New-Object Windows.Controls.TextBlock -Property @{ Text='saved:' }; \
    [void]$panel.Children.Add($said); \
    [void]$panel.Children.Add((New-Object Windows.Controls.TextBox)); \
    $window.Add_PreviewKeyDown({ if ($_.Key -eq 'S') { \
        $with = [Windows.Input.Keyboard]::Modifiers; \
        $said.Text += $(if ($with -eq 'Control') { ' once' } else { ' with ' + $with }) } })";

const SAID: &str = "saved:";

/// The element that is or says what the app has done.
fn said(read: &RawElement) -> String {
    let elements = all(read);
    let found = elements.iter().find(|e| e.name.starts_with(SAID));
    found.expect("the window says it").name.clone()
}

/// Posts Ctrl+S and then a plain S to the element `to` finds, each until the
/// window says `after`.
fn saves(
    platform: &mut WindowsPlatform,
    window: WindowHandle,
    to: impl Fn(&RawElement) -> RawElement,
    after: [&str; 2],
) {
    let ctrl = Modifiers::parse("ctrl").expect("it is a modifier");
    for (modifiers, expected) in [ctrl, Modifiers::default()].into_iter().zip(after) {
        let read = platform.snapshot(window).expect("the window is read");
        let to = to(&read).handle;
        let key = Key::Char('s');
        let press = Posted::Key { to, key }.held(modifiers);
        platform.post(window, &press).expect("it is posted");
        let mut last = String::new();
        let came = wait_for(|| {
            last = said(&platform.snapshot(window).expect("the window is read"));
            (last == expected).then_some(())
        });
        println!("RAN: {modifiers:?}: {last:?}");
        assert!(came.is_some(), "{last:?} is not {expected:?}");
    }
}

fn shown(platform: &mut WindowsPlatform) -> WindowHandle {
    let shown = (0..3).find_map(|_| {
        wait_for(|| {
            let windows = platform.windows().expect("the desktop's windows");
            let found = windows.into_iter().find(|w| w.title == "stand-in");
            found.map(|window| window.handle)
        })
    });
    shown.expect("the stand-in shows its window")
}

#[test]
#[ignore = "makes two desktops of its own in turn and starts Windows PowerShell on each"]
fn ctrl_s_saves_in_both_kinds_of_windows_forms_menus_and_the_next_key_is_plain() {
    let front = in_front();
    for kind in ["older", "newer"] {
        let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
            .expect("Windows makes a desktop and UI Automation starts");
        let job = Job::new();
        let desktop = platform.own_desktop().expect("it has one").to_owned();
        let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
        let shell = PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let script = FORM.replace("KIND", kind);
        let arguments = format!("-NoProfile -Sta -Command \"{script}\"");
        start(&job, &desktop, &shell, &arguments).expect("the stand-in starts");
        let window = shown(&mut platform);
        let field = |read: &RawElement| {
            let elements = all(read);
            let field = elements.into_iter().find(|e| e.role == Role::TextField);
            field.expect("the window has a field").clone()
        };
        // The plain S is text, which saves nothing.
        let after = ["saved: once", "saved: once"];
        saves(&mut platform, window, field, after);
        let typed = wait_for(|| {
            let read = platform.snapshot(window).expect("the window is read");
            (field(&read).value.as_deref() == Some("s")).then_some(())
        });
        assert!(typed.is_some(), "{kind}: the field took a plain s");
        drop(job);
    }
    same_front(front);
}

/// A WPF window is the one window of its app, so the key goes to that.
#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn ctrl_s_reaches_a_wpf_window_with_ctrl_and_the_next_key_without() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let job = Job::new();
    let window = own_wpf::show(&mut platform, &job, WPF);
    let after = ["saved: once", "saved: once with None"];
    saves(&mut platform, window, RawElement::clone, after);
    drop(job);
    same_front(front);
}
