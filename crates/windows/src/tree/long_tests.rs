//! Tests for `long`.

use std::sync::mpsc::channel;
use std::time::Duration;

use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::core::Result;

use super::TreeReader;
use super::held_tests::{Field, one_reader};
use crate::com::ComApartment;
use crate::until_modal::timed_out;

/// How long the app may take over a request made now, in ms.
fn now(reader: &TreeReader) -> u32 {
    // SAFETY: `automation` is a live COM object, which is all the call needs.
    unsafe { reader.automation.TransactionTimeout() }.expect("it says so")
}

#[test]
fn only_a_request_for_a_whole_window_has_longer_and_only_when_told() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let window = Field::new(0);
    let mut reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    let during = |reader: &TreeReader| reader.for_long(window.0, || Ok(now(reader)));
    assert_eq!(during(&reader), Ok(3000));

    reader.read_for_long();
    assert_eq!(during(&reader), Ok(45_000));
    assert_eq!(now(&reader), 3000);
    let failed = reader.for_long(window.0, || Err::<(), _>(E_FAIL.into()));
    assert_eq!(failed, Err(E_FAIL.into()));
    assert_eq!(now(&reader), 3000);
}

#[test]
fn an_app_that_hangs_is_not_asked_for_a_whole_window() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let mut reader = TreeReader::new(Duration::from_millis(50)).expect("UI Automation starts");
    reader.read_for_long();
    // A window whose thread takes no message until the test is over.
    let (made, window) = channel();
    let (over, wait) = channel::<()>();
    let app = std::thread::spawn(move || {
        let window = Field::new(0);
        made.send(window.0.0 as isize).expect("the test waits");
        _ = wait.recv();
    });
    let window = HWND(window.recv().expect("the window is made") as *mut _);
    let asked = reader.for_long(window, || -> Result<()> { panic!("it was asked") });
    assert!(asked.is_err_and(|error| timed_out(&error)));
    drop(over);
    app.join().expect("the thread ends");
}
