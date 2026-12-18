//! The end of the thread of a watch, without a desktop: no test here sets
//! a hook. A thread whose hooks are set needs one: `tests/person.rs`.

use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;

use crate::person::InputWatch;
use crate::person_thread::{Claim, END_WITHIN, end, run};

/// A process has one watch at a time, and so have the tests of one.
static ONE: Mutex<()> = Mutex::new(());

pub(crate) fn alone() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

#[test]
fn the_thread_ends_when_no_message_tells_it_to() {
    let _alone = alone();
    // What the thread of a watch runs, with nothing in place of its hooks.
    let claim = Claim::take().expect("no watch runs");
    let (ready, started) = mpsc::channel();
    let thread = thread::spawn(move || run(claim, || Ok(()), &ready));
    let began = started.recv().expect("the thread says how it began");
    began.expect("Windows gave it a timer");
    // By now the thread waits for a message, where no flag alone wakes it.
    sleep(Duration::from_millis(20));
    // No message is posted, as when Windows will not take the one a drop
    // posts: the timer wakes the thread, and it sees that it is to quit.
    assert!(end(thread, END_WITHIN), "it ended inside the wait");
    assert!(Claim::take().is_some(), "and let go of its claim");
}

#[test]
fn a_thread_that_lives_on_keeps_a_new_watch_from_starting() {
    let _alone = alone();
    let claim = Claim::take().expect("no watch runs");
    let (release, held) = mpsc::channel::<()>();
    let stuck = thread::spawn(move || {
        let _claim = claim;
        _ = held.recv();
    });
    let began = Instant::now();
    assert!(!end(stuck, Duration::from_millis(20)), "it lives on");
    assert!(began.elapsed() < END_WITHIN, "and the wait for it ended");

    let Err(error) = InputWatch::start(true) else {
        panic!("a watch started beside a thread that may still hold hooks");
    };
    assert_eq!(error.code, ErrorCode::Io);
    assert!(error.message.contains("has not ended"), "{error}");

    // Once that thread has ended, a watch may start again.
    drop(release);
    let deadline = Instant::now() + END_WITHIN;
    while Instant::now() < deadline {
        if Claim::take().is_some() {
            return;
        }
        sleep(Duration::from_millis(1));
    }
    panic!("the claim did not come back when the thread ended");
}
