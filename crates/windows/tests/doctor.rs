//! The facts `offhand doctor` reports, on the real desktop. Ignored by
//! default; run by hand with
//! `cargo test -p offhand-windows --test doctor -- --ignored --nocapture`.
//!
//! It starts nothing, posts no input and reads no window: it asks UI
//! Automation for the desktop's root element and for nothing of it, starts
//! the watch on Esc, and reads offhand's own access token.

#![cfg(windows)]

use std::time::Duration;

use offhand_core::actions::{Key, NamedKey};
use offhand_core::platform::Platform;
use offhand_windows::{WindowsPlatform, elevated};

#[test]
#[ignore = "asks the accessibility service and the keyboard of the real desktop"]
fn the_facts_doctor_reports() {
    let mut platform =
        WindowsPlatform::new(Duration::from_secs(5)).expect("UI Automation starts on a desktop");

    let desktop = platform.desktop_answers();
    println!(
        "RAN: the desktop's root element answers: {}",
        desktop.is_ok()
    );
    println!(
        "RAN: AutoSetFocus reads back as off: {}",
        platform.acts_behind()
    );
    let watch = platform.presses(Key::Named(NamedKey::Escape));
    println!("RAN: the watch on Esc starts: {}", watch.is_ok());
    let elevated = elevated();
    println!("RAN: this process is elevated: {elevated:?}");

    assert!(desktop.is_ok(), "the desktop has a root element");
    assert!(watch.is_ok_and(|presses| presses.is_empty()));
    assert!(elevated.is_some(), "Windows knows its own process");
}
