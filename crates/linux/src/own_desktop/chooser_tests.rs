//! A file named in the dialog of GTK 3 on the agent's own desktop. It needs
//! what `accessible_tests` needs, and `python3`.

use std::fs;

use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, OpenTarget, Platform, RawElement, WindowHandle};

use super::live_app::{Desk, soon};
use crate::platform_tests::{turn, wait_for};
use crate::tree_tests::flat;

/// Starts the app, presses its button, and gives its window and the dialog.
fn asking(desk: &mut Desk, more: &str) -> (WindowHandle, WindowHandle) {
    let page = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/own_desktop/fixtures/chooser.py"
    );
    let entry = format!("Name=Page\nExec=python3 {page} {more}");
    desk.scratch.entry("page.desktop", &entry);
    let page = OpenTarget::App("Page".to_owned());
    desk.platform.open(&page, 3).expect("the app opens");
    let platform = &mut desk.platform;
    let named = |one: &&RawElement| one.role == Role::Button && one.name == "Choose file";
    let (window, button) = wait_for(|| {
        let window = platform.windows().ok()?.first()?.handle;
        let tree = platform.snapshot(window).ok()?;
        let button = flat(&tree).into_iter().find(named)?.handle;
        Some((window, button))
    })
    .expect("a window with the button");
    assert_eq!(platform.file_dialog(window, None), Ok(None), "none is open");
    let press = ElementAction::Press;
    platform.act(button, &press).expect("it is pressed");
    let dialog = wait_for(|| platform.file_dialog(window, None).ok()?).expect("a dialog");
    assert_ne!(dialog, window);
    (window, dialog)
}

fn shows(desk: &mut Desk, window: WindowHandle, text: &str) -> bool {
    let tree = desk.platform.snapshot(window).expect("the window is read");
    flat(&tree).iter().any(|one| one.name == text)
}

#[test]
#[ignore = "starts a GTK app on a virtual X server of its own"]
fn a_file_is_named_in_the_dialog_that_opens_one() {
    let _turn = turn();
    let mut desk = Desk::new("own-chooser");
    let file = desk.scratch.at("a file, \u{e4}\u{645}.txt");
    fs::write(&file, "x").expect("a file is written");
    // Twice: the dialog keeps for the next time whether it showed its field.
    for _ in 0..2 {
        let (window, dialog) = asking(&mut desk, "");
        let named = desk.platform.file_dialog(window, Some(&file));
        assert_eq!(named, Ok(Some(dialog)));
        assert!(soon(|| shows(&mut desk, window, &file)));
        assert_eq!(desk.platform.file_dialog(window, None), Ok(None));
        desk.platform.close(window).expect("it closes");
        assert!(soon(|| desk.titles().is_empty()));
    }
}

#[test]
#[ignore = "starts a GTK app on a virtual X server of its own"]
fn a_dialog_that_saves_is_named_none() {
    let _turn = turn();
    let mut desk = Desk::new("own-chooser-save");
    let file = desk.scratch.at("kept.txt");
    fs::write(&file, "x").expect("a file is written");
    let (window, dialog) = asking(&mut desk, "save");
    let named = desk.platform.file_dialog(window, Some(&file));
    assert_eq!(named.expect_err("refused").code, ErrorCode::Refused);
    assert_eq!(desk.platform.file_dialog(window, None), Ok(Some(dialog)));
    assert!(shows(&mut desk, window, "nothing yet"));
}
