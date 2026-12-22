//! An action on a control of a WPF app whose handler opens a modal box, on
//! a desktop of offhand's own. WPF runs the handler inside UI Automation's
//! call, so there `Toggle`, `Select`, `Expand` and `Collapse` wait for the
//! box, which `own_modal`'s Win32 controls do not show. Ignored by default;
//! run by hand with
//! `cargo test -p offhand-windows --test own_modal_wpf -- --ignored --nocapture`.
//!
//! The stand-in is a window that Windows PowerShell makes, in a job that
//! ends with the test. Nothing of it comes to the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::{all, desktops, in_front, wait_for};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

/// What `limits.request_millis` is by default.
const REQUEST: Duration = Duration::from_millis(3000);

/// Each control opens a box that the window owns once it is acted on.
const SCRIPT: &str = "Add-Type -AssemblyName PresentationFramework; \
    $window = New-Object Windows.Window -Property @{ Title='stand-in'; Width=400; Height=300 }; \
    $panel = New-Object Windows.Controls.StackPanel; $window.Content = $panel; \
    $ask = { [void][Windows.MessageBox]::Show($window, 'Sure?', 'modal') }; \
    $check = New-Object Windows.Controls.CheckBox -Property @{ Content='Check' }; \
    $check.Add_Checked($ask); [void]$panel.Children.Add($check); \
    $radio = New-Object Windows.Controls.RadioButton -Property @{ Content='Radio' }; \
    $radio.Add_Checked($ask); [void]$panel.Children.Add($radio); \
    $button = New-Object Windows.Controls.Button -Property @{ Content='Button' }; \
    $button.Add_Click($ask); [void]$panel.Children.Add($button); \
    $more = New-Object Windows.Controls.Expander -Property @{ Header='More'; Content='text' }; \
    $more.Add_Expanded($ask); $more.Add_Collapsed($ask); [void]$panel.Children.Add($more); \
    [void]$window.ShowDialog()";

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn an_action_that_opens_a_modal_box_ends_as_done() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(REQUEST)
        .expect("Windows makes a desktop and UI Automation starts");
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let job = Job::new();
    let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
    let shell = PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let arguments = format!("-NoProfile -Sta -Command \"{SCRIPT}\"");
    start(&job, &desktop, &shell, &arguments).expect("the stand-in starts");
    let window = (0..2).find_map(|_| {
        wait_for(|| {
            let windows = platform.windows().expect("the desktop's windows");
            let found = windows
                .into_iter()
                .find(|window| window.title == "stand-in");
            found.map(|window| window.handle)
        })
    });
    let window = window.expect("the stand-in shows its window");
    let acted = [
        (Role::CheckBox, "Check", ElementAction::Press),
        (Role::RadioButton, "Radio", ElementAction::Press),
        (Role::Button, "Button", ElementAction::Press),
        (Role::Group, "More", ElementAction::Expand),
        (Role::Group, "More", ElementAction::Collapse),
    ]
    .map(|(role, name, action)| acts(&mut platform, window, (role, name), &action));
    let now = in_front();
    drop(job);
    drop(platform);
    let gone = wait_for(|| (!desktops().contains(&desktop)).then_some(()));
    assert_eq!(acted, [const { Ok(()) }; 5]);
    assert!(gone.is_some(), "the desktop stayed");
    println!("front window unchanged: {}", now == front);
}

/// Acts on the element, which must open a box, and closes the box.
fn acts(
    platform: &mut WindowsPlatform,
    window: WindowHandle,
    (role, name): (Role, &str),
    action: &ElementAction,
) -> Result<(), String> {
    let element = wait_for(|| {
        let root = platform.snapshot(window).ok()?;
        let mut all = all(&root).into_iter();
        let found = all.find(|element| element.role == role && element.name == name);
        found.map(|element| element.handle)
    });
    let element = element.expect("the window is read");
    let started = Instant::now();
    let said = platform.act(element, action);
    println!("{action:?} on {name:?}: {:?}, {said:?}", started.elapsed());
    let modal = wait_for(|| {
        let owned = platform.owned(window).expect("Windows lists what it owns");
        owned.first().copied()
    });
    let modal = HWND(modal.expect("the box is open").0 as *mut _);
    // By a message: UI Automation reads no box that opened in its own call.
    // SAFETY: the call takes its arguments by value.
    let closed = unsafe { PostMessageW(Some(modal), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    closed.expect("the box takes the message");
    let gone = wait_for(|| platform.owned(window).ok()?.is_empty().then_some(()));
    assert!(gone.is_some(), "the box stayed");
    said.map_err(|error| error.message)
}
