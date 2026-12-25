//! What an agent on a desktop of its own is told when a window opens on the
//! person's while its lines act, as the file dialog of some file managers
//! does. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_meanwhile -- --ignored --nocapture`.
//!
//! It opens Character Map on a desktop of offhand's own, and starts another
//! on the person's, which stands in for such a dialog: that one shows on
//! their screen for some seconds and is then ended. Nobody may open a window
//! while it runs. It needs that no Character Map runs at its start.

#![cfg(windows)]

#[allow(dead_code)]
mod own_desk;

use std::process::Command;
use std::time::Duration;

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, OpenTarget, Platform};
use offhand_windows::WindowsPlatform;
use own_desk::{find, on_the_persons_desktop, wait_for};

/// How many Character Maps have a window on the person's desktop.
fn the_persons_maps() -> usize {
    on_the_persons_desktop(|| {
        let person = WindowsPlatform::new(Duration::from_secs(5));
        let apps = person.expect("UI Automation starts").apps();
        let apps = apps.expect("the person's apps are listed").into_iter();
        apps.filter(|app| app.name.eq_ignore_ascii_case("charmap"))
            .count()
    })
}

#[test]
#[ignore = "starts Character Map on a desktop of offhand's own and one on the person's"]
fn a_window_that_opens_on_the_persons_desktop_while_a_line_acts_is_told_of_once() {
    assert_eq!(the_persons_maps(), 0, "the person has a Character Map open");
    let made = WindowsPlatform::on_own_desktop(Duration::from_secs(5));
    let mut own = made.expect("Windows makes a desktop and UI Automation starts");
    let map = OpenTarget::App("Character Map".to_owned());
    own.open(&map, 10).expect("Character Map opens there");
    let window = wait_for(|| own.windows().expect("they are listed").into_iter().next());
    let window = window.expect("it has a window there").handle;
    let none: Vec<String> = Vec::new();
    assert_eq!(own.notes(), none, "that one is where it belongs");

    let read = own.snapshot(window).expect("the window is read");
    let field = find(&read, Role::TextField, "Characters to copy :");
    let set = |own: &mut WindowsPlatform, text: &str| {
        let text = ElementAction::SetValue(text.to_owned());
        own.act(field.handle, &text).expect("the field is set");
    };
    set(&mut own, "one");
    assert_eq!(own.notes(), none, "nothing opened");

    set(&mut own, "two");
    let mut theirs = Command::new("charmap.exe").spawn().expect("it starts");
    let there = wait_for(|| (the_persons_maps() == 1).then_some(()));
    let told = own.notes();
    let again = own.notes();
    _ = theirs.kill();
    _ = theirs.wait();
    println!("RAN: {told:?}");
    assert!(there.is_some(), "it has a window on the person's desktop");
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with("a window opened on the person's desktop"));
    assert_eq!(again, none, "and it is told once");
}
