//! The watch on the person's own input: the accounting of own and other
//! input as pure code, what its thread makes of the looks a test scripts
//! for it, and, on a real X server, that input a second client posts is
//! seen and input of the platform's own is not. The last test is ignored
//! by default; `platform_tests` says how to run it and what it needs. It
//! posts real input, so it runs only where `OFFHAND_REQUIRE_DISPLAY` says
//! the display is a virtual one.
//!
//! No test here has a physical device to press: Xvfb has none that a
//! client can drive. A second client's XTEST input stands in for the
//! person, and the device of an event that is not an XTEST one is a
//! scripted fact in the unit tests.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Button, Direction, Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{InputEvent, InputKey, PersonInput, PersonWatch, Platform};

use crate::LinuxPlatform;
use crate::input::post;
use crate::person::{Kind, Sighting, Tally, counts, spawn};
use crate::platform_tests::{platform, required, turn, wait_for};
use crate::watch::EVERY;
use crate::x11::Desktop;

const FAST: Duration = Duration::from_millis(1);

fn own(kind: Kind) -> Sighting {
    Sighting { kind, xtest: true }
}

fn physical(kind: Kind) -> Sighting {
    Sighting { kind, xtest: false }
}

fn tally(moves: bool) -> Tally {
    Tally::new(Instant::now(), moves)
}

fn latest(tally: &Tally) -> Option<Instant> {
    tally.seen().expect("a watch that runs").latest
}

#[test]
fn what_input_posts_is_announced_as_presses_notches_and_moves_only() {
    let key = InputKey::Key(Key::Named(NamedKey::Escape));
    let wheel = |amount| InputEvent::Wheel {
        direction: Direction::Down,
        amount,
    };
    assert_eq!(counts(&InputEvent::KeyDown(key)), Some((Kind::Key, 1)));
    assert_eq!(
        counts(&InputEvent::PointerMove { x: 1, y: 2 }),
        Some((Kind::Move, 1))
    );
    assert_eq!(
        counts(&InputEvent::ButtonDown(Button::Left)),
        Some((Kind::Button, 1))
    );
    assert_eq!(counts(&wheel(3)), Some((Kind::Button, 3)));
    // A release is never reported, a wheel of no notches posts nothing and
    // a text's presses are counted from its layout (`typing_tests`).
    assert_eq!(counts(&InputEvent::KeyUp(key)), None);
    assert_eq!(counts(&InputEvent::ButtonUp(Button::Left)), None);
    assert_eq!(counts(&wheel(0)), None);
    assert_eq!(counts(&InputEvent::Text("a".to_owned())), None);
}

#[test]
fn an_xtest_event_that_offhand_announced_is_its_own_and_is_left_out() {
    let mut tally = tally(true);
    tally.expect((Kind::Button, 3));
    tally.expect((Kind::Key, 1));
    let now = Instant::now();
    for _ in 0..3 {
        tally.see(own(Kind::Button), now);
    }
    tally.see(own(Kind::Key), now);
    assert_eq!(latest(&tally), None);
    // Each announcement is used once: the next event is not offhand's.
    tally.see(own(Kind::Key), now);
    assert_eq!(latest(&tally), Some(now));
}

#[test]
fn an_announcement_of_one_kind_does_not_excuse_another() {
    let mut tally = tally(true);
    tally.expect((Kind::Key, 1));
    let now = Instant::now();
    tally.see(own(Kind::Button), now);
    assert_eq!(latest(&tally), Some(now));
}

#[test]
fn an_event_of_a_physical_device_always_counts_and_uses_up_no_announcement() {
    let mut tally = tally(true);
    tally.expect((Kind::Key, 1));
    let (before, after) = (Instant::now(), Instant::now());
    tally.see(physical(Kind::Key), before);
    assert_eq!(latest(&tally), Some(before));
    // The announcement is still there for offhand's own event.
    tally.see(own(Kind::Key), after);
    assert_eq!(latest(&tally), Some(before));
}

#[test]
fn another_programs_xtest_event_with_nothing_announced_counts() {
    let mut tally = tally(false);
    let now = Instant::now();
    tally.see(own(Kind::Key), now);
    assert_eq!(latest(&tally), Some(now));
}

#[test]
fn another_programs_event_takes_the_place_of_an_announced_one_and_the_count_comes_out() {
    let mut tally = tally(true);
    tally.expect((Kind::Button, 1));
    let now = Instant::now();
    // Two XTEST events, one of them offhand's: one is left out, and which
    // one cannot be told.
    tally.see(own(Kind::Button), now);
    tally.see(own(Kind::Button), now);
    assert_eq!(latest(&tally), Some(now));
}

#[test]
fn a_move_counts_only_when_moves_say_so() {
    let (mut without, mut with) = (tally(false), tally(true));
    let now = Instant::now();
    without.see(physical(Kind::Move), now);
    with.see(physical(Kind::Move), now);
    assert_eq!(latest(&without), None);
    assert_eq!(latest(&with), Some(now));
    // Without `moves`, a press still counts.
    without.see(physical(Kind::Button), now);
    assert_eq!(latest(&without), Some(now));
}

#[test]
fn an_announced_move_is_used_up_whether_or_not_moves_count() {
    let mut tally = tally(false);
    tally.expect((Kind::Move, 1));
    tally.see(own(Kind::Move), Instant::now());
    tally.see(physical(Kind::Key), Instant::now());
    // The announcement went to the move: the key counts.
    assert!(latest(&tally).is_some());
}

#[test]
fn latest_is_the_newest_moment() {
    let mut tally = tally(true);
    let first = Instant::now();
    sleep(FAST);
    let second = Instant::now();
    tally.see(physical(Kind::Key), second);
    tally.see(physical(Kind::Key), first);
    assert_eq!(latest(&tally), Some(second));
}

#[test]
fn a_retracted_announcement_excuses_nothing_and_never_goes_below_nothing() {
    let mut tally = tally(true);
    tally.expect((Kind::Key, 1));
    tally.retract((Kind::Key, 1));
    tally.retract((Kind::Key, 1));
    let now = Instant::now();
    tally.see(own(Kind::Key), now);
    assert_eq!(latest(&tally), Some(now));
}

#[test]
fn a_broken_watch_is_io_for_good_with_the_first_reason() {
    let mut tally = tally(true);
    tally.end("one".to_owned());
    tally.end("two".to_owned());
    for _ in 0..2 {
        let broken = tally.seen().expect_err("broken");
        assert_eq!(broken.code, ErrorCode::Io);
        assert!(broken.message.contains("one"), "{broken:?}");
        assert!(!broken.message.contains("two"), "{broken:?}");
    }
}

type Looks = Vec<Result<Vec<Sighting>, ErrorCode>>;

/// A thread that is told `looks` in place of the server, one a look, and
/// nothing at every look after. With it, how many looks it has made.
fn scripted(moves: bool, looks: Looks) -> (crate::person::Shared, Arc<AtomicUsize>) {
    let made = Arc::new(AtomicUsize::new(0));
    let (mut looks, counted) = (looks.into_iter(), Arc::clone(&made));
    let look = move || {
        counted.fetch_add(1, Ordering::SeqCst);
        let next = looks.next().unwrap_or(Ok(Vec::new()));
        next.map_err(|code| Error::new(code, "the server is gone"))
    };
    (spawn(FAST, moves, look).expect("a thread starts"), made)
}

fn after(made: &AtomicUsize, times: usize) {
    let done = wait_for(|| (made.load(Ordering::SeqCst) > times).then_some(()));
    done.expect("the thread keeps looking");
}

fn seen(shared: &crate::person::Shared) -> Result<PersonInput, Error> {
    shared.lock().expect("no test panics with it").seen()
}

#[test]
fn the_thread_notes_what_the_looks_show_and_leaves_out_what_was_announced() {
    let (shared, made) = scripted(true, vec![Ok(vec![own(Kind::Key)])]);
    shared
        .lock()
        .expect("no test panics with it")
        .expect((Kind::Key, 1));
    after(&made, 2);
    let first = seen(&shared).expect("a watch that runs");
    assert_eq!(first.latest, None, "the announced key is offhand's own");

    let (shared, made) = scripted(true, vec![Ok(vec![physical(Kind::Button)])]);
    after(&made, 2);
    let seen = seen(&shared).expect("a watch that runs");
    assert!(seen.latest.is_some_and(|latest| latest >= seen.since));
}

#[test]
fn a_look_the_server_does_not_answer_breaks_the_watch_for_good() {
    let (shared, made) = scripted(true, vec![Ok(Vec::new()), Err(ErrorCode::Io)]);
    after(&made, 1);
    let broken = seen(&shared).expect_err("the watch breaks");
    assert_eq!(broken.code, ErrorCode::Io);
    assert!(broken.message.contains("the server is gone"), "{broken:?}");
    // The thread has ended: it looks no more.
    let looked = made.load(Ordering::SeqCst);
    sleep(FAST * 20);
    assert_eq!(made.load(Ordering::SeqCst), looked);
    assert_eq!(seen(&shared).expect_err("for good").code, ErrorCode::Io);
}

#[test]
fn the_thread_ends_when_the_watch_is_dropped() {
    let (shared, made) = scripted(true, Vec::new());
    after(&made, 2);
    drop(shared);
    let ended = wait_for(|| {
        let looked = made.load(Ordering::SeqCst);
        sleep(FAST * 20);
        (made.load(Ordering::SeqCst) == looked).then_some(())
    });
    ended.expect("the thread stops looking");
}

/// How long a test waits before it says that nothing was seen: many looks.
fn quiet() {
    sleep(EVERY * 10);
}

fn look(platform: &mut LinuxPlatform) -> PersonInput {
    let asked = platform.person_input(PersonWatch::Look);
    asked.expect("a watch that runs").expect("a watch is there")
}

fn start(platform: &mut LinuxPlatform, moves: bool) -> PersonInput {
    let asked = platform.person_input(PersonWatch::Start { moves });
    asked.expect("the watch starts").expect("a watch runs")
}

/// Waits until a look says something was seen.
fn noticed(platform: &mut LinuxPlatform) -> bool {
    wait_for(|| look(platform).latest.map(|_| ())).is_some()
}

/// What a second client's input does to a watch that began just now,
/// where `then` posts it.
fn other_does(platform: &mut LinuxPlatform, moves: bool, then: &[InputEvent]) -> bool {
    let start = start(platform, moves);
    assert_eq!(start.latest, None, "a new watch has seen nothing");
    let other = Desktop::open(Duration::from_secs(20)).expect("a second client");
    for event in then {
        post(&other, event).expect("the second client posts");
    }
    quiet();
    look(platform).latest.is_some()
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn input_of_a_second_client_is_the_persons_and_the_platforms_own_is_not() {
    if !required() {
        println!(
            "NOT VERIFIED: the watch on the person's input: its test posts input to the display \
             DISPLAY names, which may be the person's own; set OFFHAND_REQUIRE_DISPLAY on a \
             virtual X server"
        );
        return;
    }
    let _turn = turn();
    let mut platform = platform();
    let key = InputKey::Key(Key::Char('a'));
    let (down, up) = (InputEvent::KeyDown(key), InputEvent::KeyUp(key));
    let click = [
        InputEvent::ButtonDown(Button::Left),
        InputEvent::ButtonUp(Button::Left),
    ];
    let notch = InputEvent::Wheel {
        direction: Direction::Down,
        amount: 1,
    };
    let to = |x| InputEvent::PointerMove { x, y: 30 };

    // No watch runs: nothing to look at, and ending changes nothing.
    assert_eq!(
        platform.person_input(PersonWatch::Look).expect("no watch"),
        None
    );
    assert_eq!(
        platform.person_input(PersonWatch::End).expect("no watch"),
        None
    );

    // What the platform posts itself is never reported, moves counted or
    // not: a key, a click, three notches and two moves.
    for moves in [false, true] {
        let first = start(&mut platform, moves);
        assert_eq!(first.latest, None);
        for event in [&down, &up, &click[0], &click[1], &notch, &to(10), &to(20)] {
            platform.input(event).expect("the platform posts");
        }
        let wheel = InputEvent::Wheel {
            direction: Direction::Up,
            amount: 3,
        };
        platform.input(&wheel).expect("three notches");
        quiet();
        assert_eq!(look(&mut platform).latest, None, "own input, moves {moves}");
    }

    // A second client's key, button and notch are the person's.
    assert!(other_does(
        &mut platform,
        false,
        &[down.clone(), up.clone()]
    ));
    assert!(other_does(&mut platform, false, &click));
    assert!(other_does(
        &mut platform,
        false,
        std::slice::from_ref(&notch)
    ));
    // A release alone is not.
    assert!(!other_does(&mut platform, false, std::slice::from_ref(&up)));
    assert!(!other_does(&mut platform, false, &[click[1].clone()]));
    // A move counts only when `moves` says so.
    assert!(!other_does(&mut platform, false, &[to(40), to(50)]));
    assert!(other_does(&mut platform, true, &[to(60)]));

    // Input that the platform's own post is mixed with is still seen: the
    // second client's key after two of its own.
    start(&mut platform, true);
    platform.input(&down).expect("the platform posts");
    platform.input(&up).expect("the platform posts");
    quiet();
    assert_eq!(look(&mut platform).latest, None);
    post(
        &Desktop::open(Duration::from_secs(20)).expect("a client"),
        &down,
    )
    .expect("posts");
    assert!(noticed(&mut platform));
    let _ = post(
        &Desktop::open(Duration::from_secs(20)).expect("a client"),
        &up,
    );

    // Input just before a look is seen by it: a batch's last has no next.
    start(&mut platform, false);
    let other = Desktop::open(Duration::from_secs(20)).expect("a client");
    post(&other, &down).expect("posts");
    assert!(look(&mut platform).latest.is_some(), "a key before a look");
    let _ = post(&other, &up);

    // `End` ends the watch, and a look after it finds none.
    assert_eq!(platform.person_input(PersonWatch::End).expect("ends"), None);
    assert_eq!(
        platform.person_input(PersonWatch::Look).expect("none"),
        None
    );

    // A second `Start` replaces the first: what the first saw is gone.
    assert!(other_does(&mut platform, true, &[to(70)]));
    let again = start(&mut platform, true);
    assert_eq!(again.latest, None);
    assert_eq!(look(&mut platform).latest, None);
    println!(
        "RAN: the watch on the person's input on this X server, with a second client as the person"
    );
}
