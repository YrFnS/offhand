use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::aside::{Aside, Missed};

const SOON: Duration = Duration::from_millis(20);
const LONG: Duration = Duration::from_secs(30);

/// Work that hangs until the sender is dropped, as a call to a program does
/// that hangs until the program is ended.
fn hangs() -> (Sender<()>, impl FnOnce() + Send + 'static) {
    let (ends, ended): (_, Receiver<()>) = mpsc::channel();
    (ends, move || _ = ended.recv())
}

/// Waits up to five seconds until no thread of `aside` is left behind.
fn all_ended(aside: &Aside) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        if aside.left.load(Ordering::SeqCst) == 0 {
            return true;
        }
        sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn work_that_takes_too_long_is_not_waited_for() {
    static ASIDE: Aside = Aside::new();
    assert_eq!(ASIDE.run(LONG, || 7), Ok(7));

    let (_ends, hang) = hangs();
    let started = Instant::now();
    assert_eq!(ASIDE.run(SOON, hang), Err(Missed::Late));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_panic_is_told_as_one_and_at_once() {
    static ASIDE: Aside = Aside::new();
    let started = Instant::now();
    let panics = || -> u8 { panic!("a fault of the test's own") };
    assert_eq!(ASIDE.run(LONG, panics), Err(Missed::Panicked));
    assert!(started.elapsed() < Duration::from_secs(10));
    // It left no thread behind, however often it comes.
    for _ in 0..20 {
        assert_eq!(ASIDE.run(LONG, panics), Err(Missed::Panicked));
    }
    assert_eq!(ASIDE.run(LONG, || 7), Ok(7));
}

#[test]
fn no_more_than_eight_threads_are_left_behind() {
    static ASIDE: Aside = Aside::new();
    static OTHER: Aside = Aside::new();
    let begun = Arc::new(AtomicUsize::new(0));
    let mut ends = Vec::new();
    for asked in 0..20 {
        let (end, hang) = hangs();
        ends.push(end);
        let counted = Arc::clone(&begun);
        let answer = ASIDE.run(SOON, move || {
            counted.fetch_add(1, Ordering::SeqCst);
            hang();
        });
        let wanted = if asked < 8 {
            Missed::Late
        } else {
            Missed::Full(8)
        };
        assert_eq!(answer, Err(wanted), "call {asked}");
    }
    // Another kind of work goes on as before.
    assert_eq!(OTHER.run(LONG, || 7), Ok(7));
    // Once what hung ends there is room again.
    drop(ends);
    assert!(all_ended(&ASIDE));
    assert_eq!(ASIDE.run(LONG, || 7), Ok(7));
    assert_eq!(begun.load(Ordering::SeqCst), 8);
}

#[test]
fn one_that_panics_once_it_is_left_behind_makes_room_too() {
    static ASIDE: Aside = Aside::new();
    let mut ends = Vec::new();
    for _ in 0..8 {
        let (end, hang) = hangs();
        ends.push(end);
        let late = ASIDE.run(SOON, || {
            hang();
            panic!("a fault of the test's own");
        });
        assert_eq!(late, Err(Missed::Late));
    }
    assert_eq!(ASIDE.run(LONG, || ()), Err(Missed::Full(8)));
    drop(ends);
    assert!(all_ended(&ASIDE));
    assert_eq!(ASIDE.run(LONG, || ()), Ok(()));
}

#[test]
fn a_wait_and_work_that_end_together_leave_no_count_behind() {
    static ASIDE: Aside = Aside::new();
    for _ in 0..300 {
        let answer = ASIDE.run(Duration::from_millis(1), || sleep(Duration::from_millis(1)));
        assert!(!matches!(answer, Err(Missed::Panicked)), "{answer:?}");
    }
    assert!(all_ended(&ASIDE));
}
