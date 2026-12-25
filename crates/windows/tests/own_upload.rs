//! A file handed to a web page in the file dialog of Windows, on a desktop of
//! offhand's own. Ignored by default. Run the canary first (see
//! `foreground/canary.rs`), then by hand
//! `cargo test -p offhand-windows --test own_upload -- --ignored --nocapture`.
//!
//! It starts Edge there on a profile of its own, showing a page with a button
//! that asks for a file, presses it, names a file of the test's own in the
//! dialog and waits until the page says its name and its size. The platform is
//! asked, not a session, so nobody is asked anything: a session asks the
//! person about each file, which the tests of core hold. Nothing posts input,
//! and nothing comes onto the person's screen.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_page_file;

use offhand_core::platform::{ElementAction, Platform};
use own_desk::{all, wait_for};

const PAGE: &str = r#"<!doctype html><meta charset="utf-8"><title>Offhand upload</title>
<input type="file" id="file" hidden>
<button onclick="file.click()">Pick a file</button>
<p id="got">nothing yet</p>
<script>
file.onchange = () => got.textContent = "got " + file.files[0].name + " " + file.files[0].size;
</script>
<p>the end</p>"#;

#[test]
#[ignore = "starts Edge on a desktop of its own"]
fn a_page_gets_the_file_that_is_named_in_the_dialog() {
    let name = format!("offhand upload {}, \u{e4}\u{645}.txt", std::process::id());
    let file = std::env::temp_dir().join(&name);
    std::fs::write(&file, "five!").expect("the file is written");
    let path = file.to_str().expect("a path that is text").to_owned();
    own_page_file::shown(PAGE, "Offhand upload", |mut platform, window| {
        assert_eq!(platform.file_dialog(window, None), Ok(None), "none is open");
        let root = platform.snapshot(window).expect("the page is read");
        let elements = all(&root);
        let button = elements.iter().find(|one| one.name == "Pick a file");
        let button = button.expect("the page has the button").handle;
        let pressed = platform.act(button, &ElementAction::Press);
        pressed.expect("the button is pressed");
        let dialog = wait_for(|| platform.file_dialog(window, None).ok()?);
        let dialog = dialog.expect("Edge asks for a file");
        let named = platform.file_dialog(window, Some(&path));
        assert_eq!(named, Ok(Some(dialog)));
        let told = format!("got {name} 5");
        let got = wait_for(|| {
            let root = platform.snapshot(window).ok()?;
            all(&root).iter().any(|one| one.name == told).then_some(())
        });
        assert!(got.is_some(), "the page has the file");
        assert_eq!(platform.file_dialog(window, None), Ok(None), "it closed");
    });
    std::fs::remove_file(&file).expect("the file is removed");
}
