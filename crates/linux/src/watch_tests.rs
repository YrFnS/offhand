//! The watch on a key: what its thread makes of the looks a test scripts
//! for it, and, on a real X server, that it sees a key posted there. The
//! last test is ignored by default; `platform_tests` says how to run it
//! and what it needs. It posts real input, so it runs only where
//! `OFFHAND_REQUIRE_DISPLAY` says the display is a virtual one.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{InputEvent, InputKey, Platform};

use crate::platform_tests::{platform, required, turn, wait_for};
use crate::watch::{EVERY, KEPT, Shared, Unread, is_down, spawn, unlooked};

const FAST: Duration = Duration::from_millis(1);

/// A thread that is told `states` in place of the keyboard, one a look,
/// and the last of them at every look after. With it, how many looks it
/// has made.
fn scripted(states: &[Result<bool, ErrorCode>]) -> (Shared, Arc<AtomicUsize>) {
    let looks = Arc::new(AtomicUsize::new(0));
    let (states, made) = (states.to_vec(), Arc::clone(&looks));
    let state = move || {
        let at = made.fetch_add(1, Ordering::SeqCst).min(states.len() - 1);
        states[at].map_err(|code| Error::new(code, "the server is gone"))
    };
    (spawn(FAST, state).expect("a thread starts"), looks)
}

/// Waits until the thread has made `times` looks and settled the last.
fn after(looks: &AtomicUsize, times: usize) {
    let made = wait_for(|| (looks.load(Ordering::SeqCst) > times).then_some(()));
    made.expect("the thread keeps looking");
}

fn take(unread: &Shared) -> Result<Vec<Instant>, Error> {
    unread.lock().expect("no test panics with it").take()
}

#[test]
fn a_press_is_a_key_that_was_up_and_is_down() {
    let up_down_held_up_down = [false, true, true, false, true].map(Ok);
    let (unread, looks) = scripted(&up_down_held_up_down);
    after(&looks, 5);
    let presses = take(&unread).expect("a watch that runs");
    assert_eq!(presses.len(), 2, "a key held down is one press");
    assert!(presses[0] <= presses[1]);
    assert_eq!(take(&unread).expect("a watch that runs"), []);
}

#[test]
fn the_thread_does_not_look_while_the_unread_presses_are_locked() {
    let down = Arc::new(AtomicBool::new(false));
    let theirs = Arc::clone(&down);
    let state = move || Ok(theirs.load(Ordering::SeqCst));
    let unread = spawn(FAST, state).expect("a thread starts");
    let many_looks = FAST * 30;
    sleep(many_looks);
    // A key that offhand presses and lets go with the lock held, as
    // typing does on the watched key, is down at no look.
    let own = unlooked(&unread);
    down.store(true, Ordering::SeqCst);
    sleep(many_looks);
    down.store(false, Ordering::SeqCst);
    drop(own);
    sleep(many_looks);
    assert_eq!(take(&unread).expect("a watch that runs"), []);
    // The same without the lock is a press.
    down.store(true, Ordering::SeqCst);
    sleep(many_looks);
    down.store(false, Ordering::SeqCst);
    sleep(many_looks);
    assert_eq!(take(&unread).expect("a watch that runs").len(), 1);
}

#[test]
fn a_key_already_down_when_the_watch_starts_is_no_press() {
    let (unread, looks) = scripted(&[true, true, false].map(Ok));
    after(&looks, 3);
    assert_eq!(take(&unread).expect("a watch that runs"), []);
}

#[test]
fn a_press_more_than_are_kept_breaks_the_watch_for_good() {
    let mut unread = Unread::default();
    let now = Instant::now();
    assert!((0..KEPT).all(|_| unread.keep(now)));
    assert!(!unread.keep(now));
    assert_eq!(unread.take().expect_err("broken").code, ErrorCode::Io);
    assert!(!unread.keep(now));
    assert_eq!(unread.take().expect_err("for good").code, ErrorCode::Io);
}

#[test]
fn a_look_the_server_does_not_answer_breaks_the_watch_for_good() {
    let (unread, looks) = scripted(&[Ok(false), Ok(true), Err(ErrorCode::Io)]);
    after(&looks, 2);
    let broken = wait_for(|| take(&unread).err()).expect("the watch breaks");
    assert_eq!(broken.code, ErrorCode::Io);
    assert!(broken.message.contains("the server is gone"), "{broken:?}");
    // The thread has ended: it looks no more.
    let made = looks.load(Ordering::SeqCst);
    sleep(FAST * 20);
    assert_eq!(looks.load(Ordering::SeqCst), made);
    assert_eq!(take(&unread).expect_err("for good").code, ErrorCode::Io);
}

#[test]
fn the_thread_ends_when_the_watch_is_dropped() {
    let (unread, looks) = scripted(&[Ok(false)]);
    after(&looks, 2);
    drop(unread);
    let ended = wait_for(|| {
        let made = looks.load(Ordering::SeqCst);
        sleep(FAST * 20);
        (looks.load(Ordering::SeqCst) == made).then_some(())
    });
    ended.expect("the thread stops looking");
}

#[test]
fn a_key_is_down_where_its_bit_is_set() {
    let mut keys = [0; 32];
    keys[1] = 0b0000_0010;
    keys[31] = 0b1000_0000;
    assert!(is_down(&keys, 9));
    assert!(is_down(&keys, 255));
    assert!(!is_down(&keys, 8));
    assert!(!is_down(&keys, 10));
    assert!(!is_down(&keys, 0));
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_key_posted_at_the_server_is_a_press_the_watch_reports() {
    if !required() {
        println!(
            "NOT VERIFIED: the watch on a key: its test posts the key to the display DISPLAY \
             names, which may be the person's own; set OFFHAND_REQUIRE_DISPLAY on a virtual X \
             server"
        );
        return;
    }
    let _turn = turn();
    let mut platform = platform();
    let escape = Key::Named(NamedKey::Escape);
    let (down, up) = (
        InputEvent::KeyDown(InputKey::Key(escape)),
        InputEvent::KeyUp(InputKey::Key(escape)),
    );
    // Many looks long, so that each state is seen at one even when the
    // thread is late.
    let hold = EVERY * 10;
    let tap = |platform: &mut crate::LinuxPlatform| {
        platform.input(&down).expect("the key goes down");
        sleep(hold);
        platform.input(&up).expect("the key comes up");
        sleep(hold);
    };

    let first = platform.presses(escape).expect("the watch starts");
    assert_eq!(first, [], "the first call only starts the watch");
    sleep(hold);
    let before = Instant::now();
    tap(&mut platform);
    tap(&mut platform);
    let after = Instant::now();
    let presses = platform.presses(escape).expect("the watch runs");
    assert_eq!(presses.len(), 2, "two taps are two presses");
    assert!(before <= presses[0] && presses[0] < presses[1] && presses[1] <= after);
    assert_eq!(platform.presses(escape).expect("the watch runs"), []);

    // A key held down across many looks is one press.
    platform.input(&down).expect("the key goes down");
    sleep(hold * 4);
    platform.input(&up).expect("the key comes up");
    sleep(hold);
    assert_eq!(platform.presses(escape).expect("the watch runs").len(), 1);

    // Another key ends the watch of the first, and starts with nothing.
    let enter = Key::Named(NamedKey::Enter);
    tap(&mut platform);
    assert_eq!(platform.presses(enter).expect("a new watch starts"), []);
    assert_eq!(platform.presses(escape).expect("a new watch starts"), []);

    // A key the layout has no key for cannot be watched.
    let no_key = platform.presses(Key::Char('é'));
    assert_eq!(
        no_key.expect_err("no such key").code,
        ErrorCode::Unsupported
    );
}
