//! What a press in a Windows Forms app leaves behind when it opens a dialog,
//! on a desktop of offhand's own (`own_forms/dialogs.ps1`). The press has to
//! end as done and the app has to go on answering, so that the dialog can be
//! read and answered. Ignored by default; run by name, with
//! `cargo test -p offhand-windows --test own_modal_forms -- --ignored
//! --nocapture`. Nothing comes onto the person's screen.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_forms;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, ElementHandle, Platform, RawElement};
use own_desk::{all, in_front, runs, same_front, wait_for};
use own_forms::{Form, WAIT, shell};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GUITHREADINFO, GetGUIThreadInfo, GetWindowThreadProcessId,
};

/// The element called `name`, as the windows that the form owns have it or, when
/// none does, a dialog that no window owns, or the form itself.
fn seen(form: &mut Form, role: Role, name: &str) -> Option<ElementHandle> {
    let mut windows = form.platform.owned(form.window).ok()?;
    let listed = form.platform.windows().ok()?.into_iter();
    windows.extend(listed.map(|w| w.handle).filter(|w| *w != form.window));
    windows.push(form.window);
    windows.into_iter().find_map(|window| {
        let root = form.platform.snapshot(window).ok()?;
        // The button in the table has its text as its value.
        let called = |e: &RawElement| e.name == name || e.value.as_deref() == Some(name);
        let mut shown = all(&root).into_iter();
        let found = shown.find(|element| element.role == role && called(element));
        found.map(|element| element.handle)
    })
}

fn press(form: &mut Form, role: Role, name: &str) -> Result<(), String> {
    let element = wait_for(|| seen(form, role, name));
    let element = element.unwrap_or_else(|| panic!("{role:?} {name:?} is not there"));
    let done = form.act_on(element, &ElementAction::Press);
    done.map_err(|error| error.message)
}

/// Says of a press of `name` that the platform gave up on, which fails the
/// test, whether its dialog came all the same, how long after `began`, and
/// whether the app still runs. The dialog is looked for for 30 s at most, and
/// a look at an app that does not answer takes seconds itself.
fn given_up(form: &mut Form, (name, no): (&str, &str), began: Instant) {
    let gave_up = began.elapsed();
    let came = (0..3).find_map(|_| wait_for(|| seen(form, Role::Button, no)));
    let came = match came {
        Some(_) => format!("was read {:?} after the press began", began.elapsed()),
        None => "was not read in 30 s more".to_owned(),
    };
    let mut process = 0_u32;
    // SAFETY: the pointer is to `process`, which the call fills, or leaves
    // for a handle that names no window.
    unsafe {
        let window = HWND(form.window.0 as usize as *mut _);
        GetWindowThreadProcessId(window, Some(&raw mut process));
    }
    let alive = process != 0 && runs(process);
    println!(
        "GIVEN UP: {name} after {gave_up:?}; its dialog {came}; the stand-in still runs: {alive}"
    );
}

/// Waits until the app has heard of `what`.
fn hears(form: &mut Form, what: &str) {
    let heard = wait_for(|| form.heard().ends_with(what).then_some(()));
    assert!(
        heard.is_some(),
        "{what:?} is not last in {:?}",
        form.heard()
    );
}

/// Whether the form's thread has made one of its windows the active one.
fn is_active(form: &Form) -> bool {
    let window = HWND(form.window.0 as usize as *mut _);
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the pointer is to `info`, which says its own size.
    unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(window, None), &raw mut info) }
        .expect("the thread of the form is there");
    !info.hwndActive.is_invalid()
}

/// PowerShell 7, whose Windows Forms are those of .NET.
fn modern_shell() -> PathBuf {
    let mut ask = Command::new("pwsh");
    let asked = ask.args(["-NoProfile", "-Command", "$PSHOME"]).output();
    let home = asked.expect("PowerShell 7 is installed").stdout;
    Path::new(String::from_utf8_lossy(&home).trim()).join("pwsh.exe")
}

fn each_dialog_can_be_answered(shell: &Path, access: &str) {
    let front = in_front();
    let mut form = Form::of(shell, "dialogs.ps1", access);
    // The form was shown behind, and a press leaves it there.
    assert!(!is_active(&form));
    press(&mut form, Role::Button, "Plain").expect("pressed");
    hears(&mut form, " Plain");
    press(&mut form, Role::MenuItem, "File").expect("pressed");
    press(&mut form, Role::MenuItem, "Keep").expect("pressed");
    hears(&mut form, " Keep");
    assert!(!is_active(&form));

    // The first two name no owner. They are first because Windows
    // Forms makes the form the owner once it has become active.
    let mut openers = vec![
        (Role::Button, "Loose", "No"),
        (Role::Button, "Free", "No"),
        (Role::Button, "Ask", "No"),
        (Role::MenuItem, "Tidy", "No"),
        (Role::Button, "Save", "Cancel"),
        (Role::Button, "Tool", "No"),
        (Role::CheckBox, "Check", "No"),
        (Role::RadioButton, "Radio", "No"),
    ];
    if access == "new" {
        // The older accessibility does not say that a cell is a button.
        openers.push((Role::Button, "Cell", "No"));
    }
    for (role, name, no) in openers {
        if role == Role::MenuItem {
            press(&mut form, Role::MenuItem, "File").expect("pressed");
        }
        let began = Instant::now();
        let done = press(&mut form, role, name);
        if matches!(&done, Err(why) if why.contains("did not answer in time")) {
            given_up(&mut form, (name, no), began);
        }
        assert_eq!(done, Ok(()), "{name}");
        let pressed = began.elapsed();
        let answer = seen(&mut form, Role::Button, no);
        println!(
            "{name}: pressed in {pressed:?}, dialog read by {:?}",
            began.elapsed()
        );
        assert!(answer.is_some(), "the next look has the dialog of {name}");
        assert!(pressed < WAIT, "{name} was waited out");
        let owned = form.platform.owned(form.window).expect("the form is there");
        let unowned = ["Loose", "Free"].contains(&name);
        assert_eq!(owned.is_empty(), unowned, "{name}");
        // What is behind the dialog takes no press, as from a mouse.
        let behind = press(&mut form, Role::Button, "Plain");
        assert_eq!(behind, Err("the element is disabled".to_owned()));
        press(&mut form, Role::Button, no).expect("the dialog is answered");
        hears(&mut form, &format!(" {name}={no}"));
    }

    if access == "new" {
        // A click where it is would press the header that is over it.
        press(&mut form, Role::Button, "Aside").expect("pressed");
        hears(&mut form, " Aside");
        assert!(!form.heard().contains("header"));
    }
    // The radio button is chosen by now: to choose it again opens nothing.
    let radio = seen(&mut form, Role::RadioButton, "Radio").expect("it is there");
    assert_eq!(form.act_on(radio, &ElementAction::Select), Ok(()));
    press(&mut form, Role::Button, "Plain").expect("no dialog is there");
    hears(&mut form, " Plain");

    assert_eq!(press(&mut form, Role::Button, "Quit"), Ok(()));
    same_front(front);
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn with_the_accessibility_of_version_4_8() {
    each_dialog_can_be_answered(&shell(), "new");
}

#[test]
#[ignore = "makes a desktop of its own and a window on it"]
fn with_the_accessibility_of_an_older_version() {
    each_dialog_can_be_answered(&shell(), "old");
}

#[test]
#[ignore = "makes a desktop of its own and a window on it, with PowerShell 7"]
fn with_the_windows_forms_of_net() {
    each_dialog_can_be_answered(&modern_shell(), "new");
}
