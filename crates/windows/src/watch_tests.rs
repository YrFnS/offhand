//! The watch on one key, without a keyboard: every test here feeds the
//! thread key states of its own making. No test presses a key.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{KEPT, ReadPresses};

use crate::watch::{EVERY, Shared, Watch, look, spawn, virtual_key};

/// `GetAsyncKeyState`'s answers: not down, down, and not down but pressed
/// since the last look.
const UP: i16 = 0;
const DOWN: i16 = i16::MIN;
const TAPPED: i16 = 1;

/// A watch on scripted states, one for each look and `UP` after the last,
/// that counts its looks.
fn scripted(every: Duration, states: &[i16]) -> (Shared, Arc<AtomicUsize>) {
    let mut states: VecDeque<i16> = states.iter().copied().collect();
    let looks = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&looks);
    let unread = spawn(every, move || {
        counted.fetch_add(1, Ordering::SeqCst);
        states.pop_front().unwrap_or(UP)
    });
    (unread.expect("a thread starts"), looks)
}

/// Waits until the watch has looked `times` times.
fn after(looks: &AtomicUsize, times: usize) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while looks.load(Ordering::SeqCst) < times {
        assert!(Instant::now() < deadline, "the watch stopped looking");
        sleep(Duration::from_millis(1));
    }
}

fn take(unread: &Shared) -> Result<Vec<Instant>, Error> {
    unread.lock().unwrap_or_else(PoisonError::into_inner).take()
}

fn taken(unread: &Shared) -> Vec<Instant> {
    take(unread).expect("no press was lost")
}

#[test]
fn a_press_is_a_key_that_was_up_and_is_down() {
    // Down, held, up, down again.
    assert_eq!(look(false, DOWN), (true, true));
    assert_eq!(look(true, DOWN), (false, true), "held is no new press");
    assert_eq!(look(true, UP), (false, false));
    assert_eq!(look(false, UP), (false, false));
    assert_eq!(look(false, DOWN), (true, true), "down again is one more");
}

#[test]
fn a_tap_between_two_looks_is_a_press() {
    assert_eq!(look(false, TAPPED), (true, false));
    assert_eq!(
        look(false, DOWN | TAPPED),
        (true, true),
        "one press, not two"
    );
    // The key repeats while held, so its release can carry the bit.
    assert_eq!(look(true, DOWN | TAPPED), (false, true));
    assert_eq!(look(true, TAPPED), (false, false));
}

#[test]
fn the_thread_notes_the_moment_of_each_press_in_order() {
    let start = Instant::now();
    // A press, held; a release; a tap between two looks; a second press.
    let states = [UP, DOWN, DOWN, UP, TAPPED, UP, DOWN, UP];
    let (unread, looks) = scripted(Duration::from_millis(1), &states);
    after(&looks, states.len() + 2);
    let presses = taken(&unread);
    assert_eq!(presses.len(), 3);
    assert!(presses.is_sorted());
    assert!(presses.iter().all(|press| *press >= start));
    assert!(taken(&unread).is_empty(), "a press is handed over once");
}

#[test]
fn a_key_already_down_when_the_watch_starts_is_no_press() {
    for held in [DOWN, DOWN | TAPPED, TAPPED] {
        let (unread, looks) = scripted(Duration::from_millis(1), &[held, held & DOWN, UP]);
        after(&looks, 5);
        assert!(taken(&unread).is_empty(), "{held:#x}");
    }
}

/// What there is no room for is read, and the thread looks on.
#[test]
fn a_watch_that_nobody_asks_holds_any_number_of_presses() {
    let all = 2 * KEPT + 10;
    // Up until there is a reader, then a press and a release over and over.
    let mut states: VecDeque<i16> = (0..=2 * all).map(|look| [UP, DOWN][look % 2]).collect();
    let (done, go) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let (over, may) = (Arc::clone(&done), Arc::clone(&go));
    let unread = spawn(Duration::ZERO, move || {
        if !may.load(Ordering::SeqCst) {
            return UP;
        }
        let state = states.pop_front();
        // None left means that the look before this one is over too.
        if state.is_none() {
            over.store(true, Ordering::SeqCst);
        }
        state.unwrap_or(UP)
    });
    let unread = unread.expect("a thread starts");
    let read = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&read);
    let reader: ReadPresses = Arc::new(move |mut pressed| {
        let mut into = into.lock().unwrap_or_else(PoisonError::into_inner);
        into.append(&mut pressed);
    });
    unread
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .read_by(&reader);
    go.store(true, Ordering::SeqCst);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done.load(Ordering::SeqCst) {
        assert!(Instant::now() < deadline, "the watch stopped looking");
        sleep(Duration::from_millis(1));
    }
    let mut every = read.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert_eq!(every.len(), 2 * KEPT, "they were read as they came");
    every.append(&mut taken(&unread));
    assert_eq!(every.len(), all);
    assert!(every.is_sorted());
}

#[test]
fn with_no_reader_a_press_that_does_not_fit_breaks_the_watch_and_ends_the_thread() {
    // The look it starts with, then a press and a release over and over:
    // the press that does not fit is seen at this look.
    let last = 2 * (KEPT + 1);
    let states: Vec<i16> = (0..last + 10).map(|look| [UP, DOWN][look % 2]).collect();
    let (unread, looks) = scripted(Duration::ZERO, &states);
    after(&looks, last);
    sleep(Duration::from_millis(50));
    assert_eq!(looks.load(Ordering::SeqCst), last, "it looks no more");
    assert_eq!(take(&unread).unwrap_err().code, ErrorCode::Io);
    assert_eq!(take(&unread).unwrap_err().code, ErrorCode::Io);
}

#[test]
fn the_thread_ends_when_the_watch_is_dropped() {
    let (unread, looks) = scripted(Duration::from_millis(1), &[]);
    after(&looks, 3);
    drop(unread);
    // One look may be under way; after it there is none.
    sleep(Duration::from_millis(100));
    let then = looks.load(Ordering::SeqCst);
    sleep(Duration::from_millis(100));
    assert_eq!(looks.load(Ordering::SeqCst), then);
}

/// Prints how often the thread really looks, for the record; it fails only
/// when a look takes five times as long as it should.
#[test]
fn the_thread_looks_about_as_often_as_it_is_told() {
    let (unread, looks) = scripted(EVERY, &[]);
    after(&looks, 1);
    let (start, first) = (Instant::now(), looks.load(Ordering::SeqCst));
    sleep(Duration::from_millis(500));
    let made = looks.load(Ordering::SeqCst) - first;
    let millis = start.elapsed().as_millis();
    drop(unread);
    println!("MEASURED: {made} looks in {millis} ms, asked for one every {EVERY:?}");
    assert!(made >= 10, "{made} looks in {millis} ms");
}

#[test]
fn a_key_has_a_code_unless_the_keyboard_layout_decides_it() {
    let named = |key| virtual_key(Key::Named(key));
    assert_eq!(named(NamedKey::Escape), Some(0x1B));
    assert_eq!(named(NamedKey::Enter), Some(0x0D));
    assert_eq!(named(NamedKey::PageDown), Some(0x22));
    assert_eq!(named(NamedKey::F(1)), Some(0x70));
    assert_eq!(named(NamedKey::F(24)), Some(0x87));
    assert_eq!(named(NamedKey::F(0)), None);
    assert_eq!(named(NamedKey::F(25)), None);
    assert_eq!(virtual_key(Key::Char('a')), Some(0x41));
    assert_eq!(virtual_key(Key::Char('7')), Some(0x37));
    assert_eq!(virtual_key(Key::Char('+')), None);
    assert_eq!(virtual_key(Key::Char('é')), None);

    let Err(error) = Watch::start(Key::Char('+')) else {
        panic!("no key code, no watch");
    };
    assert_eq!(error.code, ErrorCode::Unsupported);
    assert!(error.message.contains("`+`"), "{}", error.message);
}
