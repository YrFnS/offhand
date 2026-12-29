//! A measurement, not a check: per UI framework, does calling a UI
//! Automation pattern on an element of a window that is not in front change
//! the window in front, and does the action take effect? Ignored by
//! default; run by hand with
//! `cargo test -p offhand-windows --test foreground -- --ignored --nocapture`.
//!
//! Each test starts windows of its own (see `apps`), calls the patterns
//! `act.rs` calls on them directly, so that no rule of
//! `WindowsPlatform::act` for a window that is not in front stands in
//! between, and prints one line per action: how many of its runs counted,
//! in how many of those the window in front changed, and in how many the
//! action took effect. `Nothing` is a run with no call, to show what
//! finding and reading an element do by themselves.
//!
//! Every framework is measured twice: with UI Automation's `AutoSetFocus`
//! setting as it comes, on, and with it off, which is how `TreeReader`
//! makes it because of what this measured. That setting makes UI
//! Automation set the focus to an element before it calls one of the
//! element's patterns.
//!
//! A run counts only when the element's window was not in front just
//! before the call. A window that a call left in front is stopped and
//! started anew, and if the new one is in front, one more Character Map is
//! opened; whether either comes to the front is left to Windows. No test
//! posts input, moves the pointer, touches the clipboard or asks for a
//! window to come to the front. None presses Character Map's "Copy", which
//! would write the clipboard. Character Map's element names are the
//! English ones.
//!
//! Two modules here are checks and not measurements, and share the windows
//! of `apps`: `canary`, to run before anything else starts Edge, and `web`,
//! which reads and acts on a web page through `WindowsPlatform`.
//!
//! `items` is one more measurement, of the items of tabs, trees and lists,
//! with windows of its own (`items_*.ps1`, `items.html`), and a check that
//! `behind.rs` lets a press of one through only where it measures that safe.

#![cfg(windows)]

mod apps;
mod canary;
mod items;
mod measure;
mod uia;
mod web;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use measure::{Case, measure, took_effect};
use uia::Action::{Focus, Invoke, Nothing, Scroll, Select, SetValue, Toggle};
use uia::By::{self, Id, Kind, Named};
use uia::Uia;
use windows::Win32::UI::Accessibility::{
    UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId,
    UIA_EditControlTypeId, UIA_ListControlTypeId, UIA_ListItemControlTypeId,
};

/// Held by each test, so that one framework is measured at a time.
static DESKTOP: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    DESKTOP.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Measures twice: with UI Automation's `AutoSetFocus` setting as it comes,
/// on, and with it off, as `TreeReader` makes it.
fn with_each_setting(measure: impl Fn(&Uia)) {
    for auto_set_focus in [true, false] {
        measure(&Uia::new(auto_set_focus));
    }
}

/// The text field of Character Map, and its list of fonts.
const FIELD: By = Named(UIA_EditControlTypeId, "Characters to copy :");
const FONTS: Option<By> = Some(Named(UIA_ComboBoxControlTypeId, "Font :"));
const SELECT: By = Named(UIA_ButtonControlTypeId, "Select");

/// The controls that `winforms.ps1`, `wpf.ps1` and `page.html` all have,
/// under the same ids. `label` is what the button changes.
fn own_controls(label: Option<By>) -> [Case; 7] {
    let pressed = Case {
        witness: label,
        ..Case::on(Invoke, &[Id("btn")])
    };
    [
        Case::on(Nothing, &[Id("btn")]),
        pressed,
        Case::on(Toggle, &[Id("chk")]),
        Case::on(Select, &[Id("r1"), Id("r2")]),
        Case::on(SetValue, &[Id("txt")]),
        Case::on(Scroll, &[Id("lst")]),
        Case::on(Focus, &[Id("btn"), Id("txt")]),
    ]
}

#[test]
fn an_effect_is_told_from_what_the_element_reported() {
    assert!(took_effect(Invoke, "clicks 0|", "clicks 1|", ""));
    assert!(!took_effect(Toggle, "0", "0", ""));
    assert!(took_effect(Select, "false", "true", ""));
    assert!(!took_effect(Select, "true", "true", ""));
    assert!(took_effect(SetValue, "", "offhand 1\r", "offhand 1"));
    assert!(!took_effect(SetValue, "old", "old", "offhand 1"));
    assert!(!took_effect(Scroll, "0.000", "0.000", ""));
    assert!(took_effect(Focus, "false", "true", ""));
    // A call that failed leaves nothing to read, before or after.
    assert!(!took_effect(Focus, "", "", ""));
    assert!(!took_effect(Nothing, "a", "b", ""));
}

#[test]
#[ignore = "starts Character Maps on the real desktop"]
fn classic_win32() {
    let _alone = alone();
    let cases = [
        Case::on(Nothing, &[SELECT]),
        Case {
            witness: Some(FIELD),
            ..Case::on(Invoke, &[SELECT])
        },
        Case {
            opener: FONTS,
            ..Case::on(Select, &[Kind(UIA_ListItemControlTypeId)])
        },
        Case::on(SetValue, &[FIELD]),
        Case {
            opener: FONTS,
            ..Case::on(Scroll, &[Kind(UIA_ListControlTypeId)])
        },
        Case::on(Focus, &[SELECT, FIELD]),
        // Last: it adds controls to the window.
        Case::on(Toggle, &[Named(UIA_CheckBoxControlTypeId, "Advanced view")]),
    ];
    let start = || Ok(apps::character_map());
    with_each_setting(|uia| measure(uia, "Win32", &start, SELECT, &cases));
}

#[test]
#[ignore = "starts a Windows Forms window and Character Maps on the real desktop"]
fn windows_forms() {
    let _alone = alone();
    let start = || Ok(apps::scripted(include_str!("winforms.ps1")));
    let cases = own_controls(Some(Id("lbl")));
    with_each_setting(|uia| measure(uia, "WinForms", &start, Id("btn"), &cases));
}

#[test]
#[ignore = "starts a WPF window and Character Maps on the real desktop"]
fn wpf() {
    let _alone = alone();
    let start = || Ok(apps::scripted(include_str!("wpf.ps1")));
    let cases = own_controls(Some(Id("lbl")));
    with_each_setting(|uia| measure(uia, "WPF", &start, Id("btn"), &cases));
}

#[test]
#[ignore = "starts Calculator and Character Maps on the real desktop"]
fn uwp_xaml() {
    let _alone = alone();
    // Only the digit buttons: nothing else of Calculator is pressed.
    let cases = [
        Case::on(Nothing, &[Id("num1Button")]),
        Case {
            witness: Some(Id("CalculatorResults")),
            ..Case::on(Invoke, &[Id("num1Button")])
        },
        Case::on(Focus, &[Id("num2Button"), Id("num3Button")]),
    ];
    let ready = Id("num1Button");
    with_each_setting(|uia| measure(uia, "UWP", &apps::calculator, ready, &cases));
}

#[test]
#[ignore = "starts Edge on a profile of its own and Character Maps on the real desktop"]
fn chromium_web_content() {
    let _alone = alone();
    let uia = Uia::new(true);
    let start = || apps::edge(include_str!("page.html"));
    let edge = match start() {
        Ok(edge) => edge,
        Err(why) => return println!("Chromium | not measured: {why}"),
    };
    // The page loads with nothing reading the window, so that a first read
    // that finds no page element is not a page that is still loading.
    sleep(Duration::from_secs(5));
    let started = Instant::now();
    let mut reads = 0;
    let appeared = apps::wait_for(Duration::from_secs(20), || {
        reads += 1;
        uia.first(edge.window, Id("btn")).map(|_| started.elapsed())
    });
    match appeared {
        Some(_) if reads == 1 => println!("Chromium | page elements were in the first read"),
        Some(after) => println!(
            "Chromium | page elements were not in the first read; they were in read {reads}, \
             {} ms after it, with nothing done but reading again",
            after.as_millis()
        ),
        None => println!("Chromium | page elements were in none of {reads} reads over 20 s"),
    }
    drop(edge);
    // The button changes its own text.
    let cases = own_controls(None);
    with_each_setting(|uia| measure(uia, "Chromium", &start, Id("btn"), &cases));
}
