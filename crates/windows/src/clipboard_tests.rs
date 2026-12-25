//! The clipboard on a real window station.

use std::time::Duration;

use offhand_core::error::ErrorCode;
use offhand_core::platform::{Clipboard as _, Held};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::core::w;

use crate::clipboard::WindowsClipboard;
use crate::clipboard::forms::{Form, TEXT, of_plain};
use crate::clipboard::opened::{Opened, sequence};

const PATIENCE: Duration = Duration::from_secs(5);

/// An app of the person's puts `forms` there.
fn copies(forms: &[Form]) {
    let mut opened = Opened::within(PATIENCE).expect("nobody keeps it open");
    opened.replace(forms).expect("Windows takes it");
}

/// Every form there, but the ones Windows makes of the others.
fn there(formats: &[u32]) -> Vec<Form> {
    let opened = Opened::within(PATIENCE).expect("nobody keeps it open");
    let form = |&format: &u32| {
        let bytes = opened.bytes(format, usize::MAX).expect("it is read")?;
        Some(Form { format, bytes })
    };
    formats.iter().filter_map(form).collect()
}

#[test]
#[ignore = "uses the real clipboard and puts back what was there"]
fn what_the_person_copied_comes_back_whole_and_a_secret_is_not_read() {
    let mut persons = WindowsClipboard::new(PATIENCE);
    persons.keep().expect("what was there before the test");

    // SAFETY: the names are literals.
    let (html, viewer) = unsafe {
        (
            RegisterClipboardFormatW(w!("HTML Format")),
            RegisterClipboardFormatW(w!("Clipboard Viewer Ignore")),
        )
    };
    let theirs = [
        of_plain("theirs"),
        Form {
            format: html,
            bytes: (1..=250).cycle().take(300_000).collect(),
        },
    ];
    copies(&theirs);

    let mut ours = WindowsClipboard::new(PATIENCE);
    let held = ours.held().expect("it is looked at");
    let before = held.stamp;
    assert!(held.text && !held.secret, "{held:?}");
    assert_eq!(ours.text(100).expect("read"), "theirs");
    assert_eq!(ours.text(3).expect("read"), "the");

    ours.keep().expect("all of it can be kept");
    ours.put("one\ntwo").expect("put");
    let held = ours.held().expect("it is looked at");
    assert!(held.text && !held.secret, "our own text: {held:?}");
    assert_ne!(held.stamp, before);
    assert_eq!(ours.text(100).expect("read"), "one\ntwo");
    // Another program is told to leave it alone.
    let mut other = WindowsClipboard::new(PATIENCE);
    assert!(other.held().expect("it is looked at").secret);
    let refused = other.text(100).expect_err("not read");
    assert_eq!(refused.code, ErrorCode::Refused);

    ours.put("").expect("cleared");
    let Held { text, .. } = ours.held().expect("it is looked at");
    assert!(!text);
    ours.give_back(false).expect("given back");
    let formats = [TEXT, html];
    assert_eq!(there(&formats), theirs);

    // Left alone when the person put something else there meanwhile.
    ours.keep().expect("kept");
    ours.put("ours").expect("put");
    copies(&[of_plain("newer")]);
    ours.give_back(true).expect("left");
    drop(ours);
    assert_eq!(there(&formats), [of_plain("newer")]);

    // A platform that is dropped gives it back too.
    let mut dropped = WindowsClipboard::new(PATIENCE);
    dropped.keep().expect("kept");
    dropped.put("ours").expect("put");
    drop(dropped);
    assert_eq!(there(&formats), [of_plain("newer")]);

    // A password manager's mark, and what comes back keeps it.
    let marked = [
        of_plain("hunter2"),
        Form {
            format: viewer,
            bytes: vec![0],
        },
    ];
    copies(&marked);
    let mut ours = WindowsClipboard::new(PATIENCE);
    assert!(ours.held().expect("it is looked at").secret);
    ours.text(100).expect_err("not read");
    ours.keep().expect("kept, not read");
    ours.put("ours").expect("put");
    ours.give_back(false).expect("given back");
    assert!(ours.held().expect("it is looked at").secret);

    persons.give_back(false).expect("as before the test");
}

#[test]
#[ignore = "uses the real clipboard and puts back what was there"]
fn a_program_that_keeps_it_open_holds_nobody_up_and_changes_nothing() {
    let mut persons = WindowsClipboard::new(PATIENCE);
    persons.keep().expect("what was there before the test");
    copies(&[of_plain("theirs")]);
    let quick = Duration::from_millis(300);
    let mut ours = WindowsClipboard::new(quick);
    ours.keep().expect("kept");

    let held = Opened::within(PATIENCE).expect("nobody keeps it open");
    let before = sequence();
    let error = ours.put("ours").expect_err("it is not free");
    assert_eq!(error.code, ErrorCode::Io, "{error:?}");
    drop(held);
    std::thread::sleep(quick * 2);
    assert_eq!(sequence(), before, "no late put landed");
    assert_eq!(there(&[TEXT]), [of_plain("theirs")]);
    ours.give_back(false).expect("it is free again");

    persons.give_back(false).expect("as before the test");
}
