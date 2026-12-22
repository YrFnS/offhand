use std::cell::Cell;
use std::sync::mpsc;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::UI::Accessibility::{UIA_E_ELEMENTNOTENABLED, UIA_E_TIMEOUT};
use windows::core::{Error, HRESULT};

use crate::until_modal::wait;

fn failed(code: u32) -> Result<(), Error> {
    Err(HRESULT(code as i32).into())
}

#[test]
fn a_box_ends_the_wait_as_done_while_the_call_is_out_or_after_it_timed_out() {
    let (said, done) = mpsc::channel();
    assert_eq!(wait(&done, || true), Ok(()));
    said.send(failed(UIA_E_TIMEOUT))
        .expect("the channel is open");
    assert_eq!(wait(&done, || true), Ok(()));
}

#[test]
fn a_call_the_app_refused_has_failed_whatever_box_is_there() {
    let (said, done) = mpsc::channel();
    let refused = failed(UIA_E_ELEMENTNOTENABLED);
    said.send(refused.clone()).expect("the channel is open");
    assert_eq!(wait(&done, || true), refused);
    // The refusal comes a moment after the box was seen.
    let looks = Cell::new(0);
    let late = || {
        looks.set(looks.get() + 1);
        said.send(refused.clone()).expect("the channel is open");
        true
    };
    assert_eq!(wait(&done, late), refused);
    assert_eq!(looks.get(), 1);
}

#[test]
fn with_no_box_what_the_call_said_stands() {
    let (said, done) = mpsc::channel();
    for answer in [failed(UIA_E_TIMEOUT), Err(E_FAIL.into()), Ok(())] {
        said.send(answer.clone()).expect("the channel is open");
        assert_eq!(wait(&done, || false), answer);
    }
    // A thread that ended and said nothing did not do it.
    drop(said);
    assert!(wait(&done, || false).is_err());
}
