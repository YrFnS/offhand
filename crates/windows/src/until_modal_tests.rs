use std::cell::Cell;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{UIA_E_ELEMENTNOTENABLED, UIA_E_TIMEOUT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, MSG, PostMessageW,
    WINDOW_EX_STYLE, WM_CLOSE, WS_POPUP,
};
use windows::core::{Error, HRESULT, w};

use crate::until_modal::{answers, timed_out, wait};

fn failed(code: u32) -> Result<(), Error> {
    Err(HRESULT(code as i32).into())
}

#[test]
fn a_box_ends_the_wait_as_done_while_the_call_is_out_or_after_it_timed_out() {
    let (said, done) = mpsc::channel();
    assert_eq!(wait(&done, None, || true), Ok(()));
    said.send(failed(UIA_E_TIMEOUT))
        .expect("the channel is open");
    assert_eq!(wait(&done, None, || true), Ok(()));
}

#[test]
fn a_call_that_says_nothing_in_its_time_has_timed_out_unless_a_box_is_there() {
    // Kept open: a call whose thread ended has failed.
    let (_open, done) = mpsc::channel::<Result<(), Error>>();
    let (most, began) = (Duration::from_millis(50), Instant::now());
    let waited = wait(&done, Some(most), || false);
    assert!(waited.is_err_and(|error| timed_out(&error)));
    assert!(began.elapsed() >= most, "{:?}", began.elapsed());
    assert_eq!(wait(&done, Some(most), || true), Ok(()));
}

#[test]
fn done_said_as_the_time_ends_has_timed_out_unless_a_box_is_there() {
    let (said, done) = mpsc::channel();
    let says = |answer: Result<(), Error>, most: Duration, boxed: bool| {
        said.send(answer).expect("the channel is open");
        wait(&done, Some(most), || boxed)
    };
    // With less than a tick of Windows' clock left, and read after the end.
    for left in [Duration::from_millis(15), Duration::ZERO] {
        let late = says(Ok(()), left, false);
        assert!(late.is_err_and(|error| timed_out(&error)), "{left:?}");
        // A box is the app's answer to it, as to any call that timed out.
        assert_eq!(says(Ok(()), left, true), Ok(()), "{left:?}");
        // A refusal is the app's, whenever it comes.
        let refused = failed(UIA_E_ELEMENTNOTENABLED);
        assert_eq!(says(refused.clone(), left, false), refused, "{left:?}");
    }
    // What the call says in its time stands, and is not waited for.
    let (most, began) = (Duration::from_secs(10), Instant::now());
    assert_eq!(says(Ok(()), most, false), Ok(()));
    assert!(began.elapsed() < most / 2, "{:?}", began.elapsed());
}

#[test]
fn a_call_the_app_refused_has_failed_whatever_box_is_there() {
    let (said, done) = mpsc::channel();
    let refused = failed(UIA_E_ELEMENTNOTENABLED);
    said.send(refused.clone()).expect("the channel is open");
    assert_eq!(wait(&done, None, || true), refused);
    // The refusal comes a moment after the box was seen.
    let looks = Cell::new(0);
    let late = || {
        looks.set(looks.get() + 1);
        said.send(refused.clone()).expect("the channel is open");
        true
    };
    assert_eq!(wait(&done, None, late), refused);
    assert_eq!(looks.get(), 1);
}

#[test]
fn with_no_box_what_the_call_said_stands() {
    let (said, done) = mpsc::channel();
    for answer in [failed(UIA_E_TIMEOUT), Err(E_FAIL.into()), Ok(())] {
        said.send(answer.clone()).expect("the channel is open");
        assert_eq!(wait(&done, None, || false), answer);
    }
    // A thread that ended and said nothing did not do it.
    drop(said);
    assert!(wait(&done, None, || false).is_err());
}

#[test]
fn a_box_whose_app_is_busy_has_not_answered() {
    let (made, window) = mpsc::channel();
    let (go_on, busy) = mpsc::channel();
    let app = thread::spawn(move || {
        // SAFETY: the class is a literal, and the window, which is never
        // shown, is this thread's own.
        unsafe {
            let (at, none) = (WINDOW_EX_STYLE(0), None);
            let window = CreateWindowExW(
                at,
                w!("STATIC"),
                none,
                WS_POPUP,
                0,
                0,
                9,
                9,
                None,
                None,
                None,
                None,
            )
            .expect("Windows makes it");
            made.send(window.0 as usize).expect("the test listens");
            busy.recv().expect("the test says when");
            let mut message = MSG::default();
            while GetMessageW(&raw mut message, None, 0, 0).0 > 0 && message.message != WM_CLOSE {
                DispatchMessageW(&raw const message);
            }
            DestroyWindow(window).expect("it is there");
        }
    });
    let window = HWND(window.recv().expect("the window is made") as *mut _);
    assert!(!answers(window));
    go_on.send(()).expect("the app waits");
    // Its thread may take a moment to come to its messages.
    let answered = (0..200).any(|_| answers(window));
    // SAFETY: the call takes its arguments by value.
    let closed = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    closed.expect("the window is there");
    app.join().expect("the app ends");
    assert!(answered);
    assert!(!answers(window), "a window that is gone does not answer");
}
