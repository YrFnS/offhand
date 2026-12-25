//! `set` on the sliders of a WPF app, on a desktop of offhand's own. A
//! slider there offers no way to set it but its range. Ignored by default;
//! run by hand with
//! `cargo test -p offhand-windows --test own_sliders -- --ignored --nocapture`.
//!
//! The window is one that Windows PowerShell makes, in a job that ends with
//! the test. Nothing of it comes to the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_wpf;

use std::time::Duration;

use offhand_core::error::Error;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_browser_edge::Job;
use own_desk::{find, wait_for};

/// Two sliders, and a line that notes what the app hears of the first.
const PANEL: &str = "$told = New-Object Windows.Controls.TextBlock -Property @{ Text='told:' }; \
    [void]$panel.Children.Add($told); \
    foreach ($name in 'Loud', 'Fixed') { \
        $slider = New-Object Windows.Controls.Slider -Property @{ Maximum=10; Value=2 }; \
        [Windows.Automation.AutomationProperties]::SetName($slider, $name); \
        $slider.IsEnabled = $name -eq 'Loud'; [void]$panel.Children.Add($slider); \
        if ($name -eq 'Loud') { \
            $slider.Add_ValueChanged({ param($s, $e) $told.Text += ' ' + $e.NewValue }) } }";

fn set(
    platform: &mut WindowsPlatform,
    window: WindowHandle,
    name: &str,
    to: &str,
) -> Result<(), Error> {
    let root = platform.snapshot(window).expect("the window is read");
    let slider = find(&root, Role::Slider, name).handle;
    platform.act(slider, &ElementAction::SetValue(to.to_owned()))
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_wpf_slider_takes_a_number_inside_its_range() {
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(3))
        .expect("Windows makes a desktop and UI Automation starts");
    let job = Job::new();
    let window = own_wpf::show(&mut platform, &job, PANEL);
    let root = platform.snapshot(window).expect("the window is read");
    for (name, sets) in [("Loud", true), ("Fixed", false)] {
        let slider = find(&root, Role::Slider, name);
        assert_eq!(slider.value.as_deref(), Some("2"), "{name}");
        assert_eq!(slider.capabilities.set_value, sets, "{name}");
    }

    set(&mut platform, window, "Loud", "7.5").expect("the slider is set");
    for (name, to, why) in [
        ("Loud", "11", "0 to 10"),
        ("Loud", "-1", "0 to 10"),
        ("Loud", "loud", "a number"),
        ("Fixed", "5", "only be read"),
    ] {
        let refused = set(&mut platform, window, name, to).expect_err("it is refused");
        assert!(refused.message.contains(why), "{name} {to}: {refused}");
    }

    let told = wait_for(|| {
        let root = platform.snapshot(window).ok()?;
        let slider = find(&root, Role::Slider, "Loud").value;
        let told = own_desk::all(&root).iter().any(|e| e.name == "told: 7.5");
        (told && slider.as_deref() == Some("7.5")).then_some(())
    });
    assert!(told.is_some(), "the app heard of the one number, once");
    let fixed = platform.snapshot(window).expect("the window is read");
    let fixed = find(&fixed, Role::Slider, "Fixed").value;
    assert_eq!(fixed.as_deref(), Some("2"));
}
