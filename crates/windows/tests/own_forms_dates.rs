//! `set` and typed text on the date pickers of Windows Forms, and what their
//! app hears of it, on a desktop of offhand's own (`own_forms/dates.ps1`).
//! Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_forms_dates -- --ignored --nocapture`.
//!
//! Windows PowerShell makes the window, and PowerShell 7 for the Windows
//! Forms of .NET, in a job that ends with the test. Nothing of it comes to
//! the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_forms;

use std::path::{Path, PathBuf};
use std::process::Command;

use offhand_core::actions::{Key, NamedKey};
use offhand_core::perception::Role;
use offhand_core::platform::{ElementHandle, Platform, Posted};
use own_desk::{all, find, in_front, same_front, wait_for};
use own_forms::{Form, shell};

/// What the app hears while the picker `name` is set to `to`, and what the
/// line answers.
fn set(form: &mut Form, name: &str, to: &str) -> (String, Result<(), String>) {
    let mut answer = Ok(());
    let news = form.news(|form| answer = form.set((Role::ComboBox, name), to));
    println!("set {name} {to:?}: {answer:?}, heard {news:?}");
    (news, answer)
}

fn refused(form: &mut Form, name: &str, to: &str, why: &str) {
    let (news, answer) = set(form, name, to);
    let refusal = answer.expect_err("it is refused");
    assert!(refusal.contains(why), "{name} {to}: {refusal}");
    assert_eq!(news, "", "{name} {to}");
}

/// Posts what `what` makes of the picker `name`.
fn post(form: &mut Form, name: &str, what: impl FnOnce(ElementHandle) -> Posted) {
    let picker = find(&form.read(), Role::ComboBox, name).handle;
    let posted = form.platform.post(form.window, &what(picker));
    posted.expect("it is posted");
}

fn dates_are_set(shell: &Path) {
    let before = in_front();
    let mut form = Form::of(shell, "dates.ps1", "");
    let root = form.read();
    let pickers = || all(&root).into_iter().filter(|e| e.role == Role::ComboBox);
    for picker in pickers() {
        assert!(picker.capabilities.set_value, "{}", picker.name);
        assert_eq!(picker.state.enabled, picker.name != "Off");
    }
    assert_eq!(pickers().count(), 10);

    // The app hears of the date, last, and with what the line leaves out as
    // it was. Set again to the same, it hears nothing.
    for (name, to, hears) in [
        ("Short", "2027-03-14", "2027-03-14T07:08:09"),
        ("Short", "2028-02-29", "2028-02-29T07:08:09"),
        ("Short", "2027-01-31", "2027-01-31T07:08:09"),
        ("Long", "2027-12-31", "2027-12-31T07:08:09"),
        ("Time", "07:30", "2026-05-06T07:30:00"),
        ("Time", "12:00", "2026-05-06T12:00:00"),
        ("Time", "00:59:59", "2026-05-06T00:59:59"),
        ("Month", "2027-03-31", "2027-03-31T07:08:09"),
        ("Boxed", "2027-03-14T00:00", "2027-03-14T00:00:00"),
        ("Range", "2026-12-31", "2026-12-31T00:00:00"),
        ("Range", "2026-05-01", "2026-05-01T00:00:00"),
        ("Spin", "2027-03-14", "2027-03-14T07:08:09"),
    ] {
        let (news, answer) = set(&mut form, name, to);
        assert_eq!(answer, Ok(()), "{name} {to}");
        assert!(
            news.ends_with(&format!(" {name}={hears}")),
            "{name} {to}: {news}"
        );
        assert!(news.matches('=').count() <= 3, "{name} {to}: {news}");
        assert_eq!(set(&mut form, name, to), (String::new(), Ok(())));
    }

    refused(&mut form, "Short", "3/14/2027", "2027-03-14");
    refused(&mut form, "Short", "2027-02-30", "2027-03-14");
    refused(&mut form, "Short", "07:30", "shows no time");
    refused(&mut form, "Time", "2027-03-14", "shows no date");
    refused(
        &mut form,
        "Range",
        "2027-03-14",
        "2026-05-01T00:00:00 to 2026-12-31T00:00:00",
    );
    refused(&mut form, "Off", "2027-03-14", "disabled");

    // An open calendar takes the keys, and Escape closes it.
    let key = |key| {
        move |to| Posted::Key {
            to,
            key: Key::Named(key),
        }
    };
    post(&mut form, "Short", key(NamedKey::F(4)));
    refused(&mut form, "Short", "2029-07-08", "calendar is open");
    post(&mut form, "Short", key(NamedKey::Escape));
    let (news, answer) = set(&mut form, "Short", "2029-07-08");
    assert_eq!(answer, Ok(()));
    assert!(news.ends_with(" Short=2029-07-08T07:08:09"), "{news}");

    // Typed as a person would, after which no button was pressed by a digit.
    // Nothing is selected in a picker that had no key yet, and `right` does it.
    post(&mut form, "Typed", key(NamedKey::Right));
    let text = "2027-03-14".to_owned();
    post(&mut form, "Typed", |to| Posted::Text { to, text });
    let whole = " Typed=2027-03-14T07:08:09";
    let typed = wait_for(|| form.heard().ends_with(whole).then_some(()));
    let heard = form.heard();
    assert!(typed.is_some() && !heard.contains("PRESSED"), "{heard}");

    // The box that the app shows on the news of it does not hold the line.
    let (_, answer) = set(&mut form, "Asks", "2027-03-14");
    let heard = form.heard();
    assert_eq!(answer, Ok(()), "{heard}");
    assert!(heard.ends_with(" Asks=2027-03-14T07:08:09"), "{heard}");
    same_front(before);
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn with_the_windows_forms_of_net_framework() {
    dates_are_set(&shell());
}

#[test]
#[ignore = "makes a desktop of its own and starts PowerShell 7 on it"]
fn with_the_windows_forms_of_net() {
    let mut ask = Command::new("pwsh");
    let asked = ask.args(["-NoProfile", "-Command", "$PSHOME"]).output();
    let home = asked.expect("PowerShell 7 is installed").stdout;
    let home = PathBuf::from(String::from_utf8_lossy(&home).trim());
    dates_are_set(&home.join("pwsh.exe"));
}
