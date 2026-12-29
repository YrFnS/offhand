//! Tests for `long`.

use std::sync::mpsc::channel;
use std::time::Duration;

use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::core::Result;

use super::held_tests::{Field, one_reader};
use super::{TreeReader, hung};
use crate::com::ComApartment;
use crate::until_modal::timed_out;

/// How long the app may take over a request made now, in ms.
fn now(reader: &TreeReader) -> u32 {
    // SAFETY: `automation` is a live COM object, which is all the call needs.
    unsafe { reader.automation.TransactionTimeout() }.expect("it says so")
}

#[test]
fn only_a_request_for_a_whole_window_has_longer_on_either_desktop() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let window = Field::new(0);
    // As `WindowsPlatform::new` makes it, for the person's desktop too.
    let reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    let during = |reader: &TreeReader| reader.for_long(window.0, || Ok(now(reader)));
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
    let reader = TreeReader::new(Duration::from_millis(50)).expect("UI Automation starts");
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

#[test]
#[ignore = "waits 5 s, until Windows calls a window hung"]
fn a_window_that_windows_calls_hung_is_asked_neither_for_long_nor_for_its_focus() {
    let _one = one_reader();
    let _apartment = ComApartment::new().expect("COM starts");
    let reader = TreeReader::new(Duration::from_secs(3)).expect("UI Automation starts");
    // A window, never shown, whose thread takes no message until the test
    // is over.
    let (made, window) = channel();
    let (over, wait) = channel::<()>();
    let app = std::thread::spawn(move || {
        let window = Field::new(0);
        made.send(window.0.0 as isize).expect("the test waits");
        _ = wait.recv();
    });
    let window = HWND(window.recv().expect("the window is made") as *mut _);
    let started = std::time::Instant::now();
    while hung::awake(window).is_ok() && started.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let hung_after = started.elapsed();
    let asked = reader.for_long(window, || -> Result<()> { panic!("it was asked") });
    let focused = reader.focused(window);
    let both = started.elapsed() - hung_after;
    println!("RAN: Windows called a window hung after {hung_after:?}; then {both:?} for both");
    println!("RAN: a long request: {asked:?}; the element with the keyboard: {focused:?}");
    drop(over);
    app.join().expect("the thread ends");
    // Each with the error of a hung window, not that of one that was slow.
    let says = |error: &windows::core::Error| hung::said(error).is_some();
    assert!(asked.is_err_and(|error| says(&error)));
    assert!(focused.is_err_and(|error| says(&error)));
}
