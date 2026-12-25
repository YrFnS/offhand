//! What is held of the presses nobody asked about. Which of them make a
//! stop is tested where they are read (`session::unread_tests`).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{KEPT, ReadPresses, Unread};
use crate::error::ErrorCode;

fn moments(count: usize) -> Vec<Instant> {
    let start = Instant::now();
    let after = |millis| start + Duration::from_millis(millis);
    (0..count as u64).map(after).collect()
}

#[test]
fn the_reader_gets_each_press_once_and_in_order() {
    let read = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&read);
    let reader: ReadPresses = Arc::new(move |pressed| into.lock().unwrap().push(pressed));
    let mut unread = Unread::default();
    unread.read_by(&reader);
    let all = moments(3 * KEPT + 7);
    for press in &all {
        assert!(unread.keep(*press), "nothing breaks it");
    }
    // Read only when one more came than is held, all of them at once.
    let mut seen = read.lock().unwrap().clone();
    let sizes: Vec<usize> = seen.iter().map(Vec::len).collect();
    assert_eq!(sizes, [KEPT; 3]);
    seen.push(unread.take().unwrap());
    assert_eq!(seen.concat(), all);
    assert_eq!(unread.take(), Ok(Vec::new()));
}

#[test]
fn a_press_that_nobody_reads_and_that_does_not_fit_breaks_the_watch_for_good() {
    let now = Instant::now();
    let mut unread = Unread::default();
    // Below the limit, and at it, nothing changes.
    for kept in [KEPT - 1, KEPT] {
        assert!((0..kept).all(|_| unread.keep(now)));
        assert_eq!(unread.take().map(|presses| presses.len()), Ok(kept));
    }
    assert!((0..KEPT).all(|_| unread.keep(now)));
    assert!(!unread.keep(now), "one more than are kept");
    // A reader that comes later cannot mend it: a press was lost.
    let reader: ReadPresses = Arc::new(|_| {});
    unread.read_by(&reader);
    assert!(!unread.keep(now));
    for _ in 0..2 {
        let error = unread.take().expect_err("a press was lost");
        assert_eq!(error.code, ErrorCode::Io);
        let why = "more presses of the watched key went unread than the 256 offhand keeps, so \
                   offhand can no longer say what the person pressed; only restarting it continues";
        assert_eq!(error.message, why);
    }
}

#[test]
fn a_look_that_failed_breaks_the_watch_for_good_with_the_first_reason() {
    let mut unread = Unread::default();
    unread.keep(Instant::now());
    unread.end("the server is gone".to_owned());
    unread.end("another reason".to_owned());
    assert!(!unread.keep(Instant::now()));
    for _ in 0..2 {
        let error = unread.take().expect_err("broken");
        assert!(error.message.starts_with("the server is gone, so"));
    }
}
