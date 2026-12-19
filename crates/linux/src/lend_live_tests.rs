//! Lent keys on a real X server: a reader slower than the wait after each
//! character, an offhand killed while a key is lent and Shift is held,
//! and a lend that fails. Ignored by default; `platform_tests` says how
//! to run them. They post real input, so they run only where
//! `OFFHAND_REQUIRE_DISPLAY` says the display is a virtual one. They need
//! the X server alone, and `kill`.

use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::platform::{InputEvent, Platform};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt as _, EventMask, KEY_PRESS_EVENT, KEY_RELEASE_EVENT,
    KeyButMask,
};

use crate::capture_tests::done;
use crate::input::{announced, fake};
use crate::keysym::{NO_SYMBOL, SHIFT_L, is_lent};
use crate::lend::Lends;
use crate::person::Person;
use crate::platform_tests::{PATIENCE, Started, platform, turn, wait_for};
use crate::typing::{Layout, Typing};
use crate::typing_live_tests::{recorder, settled, skipped, type_each, typed_into};
use crate::watch::EVERY;
use crate::x11::Desktop;

/// How long after a press the slow reader gets to it: eight times the
/// default wait after a character.
const LATE: Duration = Duration::from_millis(40);
const AIN: u32 = 0x0100_0639;

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_reader_slower_than_the_wait_after_a_character_reads_every_lent_one() {
    if skipped("typing to a slow reader") {
        return;
    }
    let _turn = turn();
    // With the default wait after a character.
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let before = Layout::read(&own).expect("the layout");
    // Lent characters one after another, one of them twice, and keys of
    // the layout between them, one with Shift.
    let text = "aλعλ😀é!ب1";
    let recording = recorder(window, text.chars().count(), LATE);

    let began = Instant::now();
    type_each(&mut platform, text);
    let typed = began.elapsed();
    assert_eq!(recording.join().expect("the recorder ends"), text);
    let read = began.elapsed();

    drop(platform);
    assert_eq!(Layout::read(&own).expect("the layout"), before);
    done(own.conn().destroy_window(window));
    println!(
        "RAN: {} characters typed in {typed:?} and read as typed by a reader {LATE:?} late to \
         each press, done after {read:?}",
        text.chars().count()
    );
}

/// Set for the child of the test below, which lends a key, holds Shift
/// and waits to be killed.
const CHILD: &str = "OFFHAND_TEST_LENDS_AND_WAITS";

/// Lends the last spare key an Arabic letter, holds Shift and never
/// returns: no guard runs when the process is killed.
fn lend_hold_and_wait() -> ! {
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let layout = Layout::read(&own).expect("the layout");
    let mut lends = Lends::default();
    let lent = lends.lend(&own, &layout.spares(), layout.per, AIN);
    lent.expect("a key is lent");
    let shift = layout.key_for(SHIFT_L, 0).expect("a Shift key").0;
    let _held = lends.hold(&own, shift).expect("Shift is held");
    loop {
        sleep(PATIENCE);
    }
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn what_a_killed_offhand_left_lent_and_held_is_given_back_by_the_next_one() {
    if std::env::var_os(CHILD).is_some() {
        lend_hold_and_wait();
    }
    if skipped("giving back what a killed offhand left") {
        return;
    }
    let _turn = turn();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let before = Layout::read(&own).expect("the layout");
    let spare = *before.spares().last().expect("a spare key");
    let lent = || {
        let layout = Layout::read(&own).expect("the layout");
        layout.of(spare).is_some_and(|names| is_lent(names, AIN))
    };
    let shift = || {
        let asked = own.conn().query_pointer(own.root).expect("a request");
        let mask = asked.reply().expect("the server answers").mask;
        mask.contains(KeyButMask::SHIFT)
    };
    let marked = || {
        let mark = own.property(own.root, own.atoms._OFFHAND_LENT, 1);
        mark.expect("the server answers")
            .expect("the root window")
            .value_len
            > 0
    };
    let this =
        "lend_live_tests::what_a_killed_offhand_left_lent_and_held_is_given_back_by_the_next_one";

    for signal in ["-TERM", "-INT", "-KILL"] {
        let child = Command::new(std::env::current_exe().expect("this program"))
            .args(["--ignored", "--exact", this, "--nocapture"])
            .env(CHILD, "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let mut child = Started(child.expect("the child starts"));
        let left = wait_for(|| (lent() && shift() && marked()).then_some(()));
        left.expect("the child lends a key, holds Shift and marks both");

        // While that offhand lives, another leaves its key and its Shift
        // alone: with Shift held it types nothing.
        let mut beside = platform();
        let refused = beside.input(&InputEvent::Text("1".to_owned()));
        assert_eq!(refused.expect_err("Shift is held").code, ErrorCode::Refused);
        drop(beside);
        assert!(
            lent() && shift() && marked(),
            "left to the offhand that lives"
        );

        let id = child.0.id().to_string();
        let killed = Command::new("kill").args([signal, &id]).status();
        assert!(killed.expect("kill runs").success(), "{signal}");
        let ended = wait_for(|| child.0.try_wait().ok().flatten());
        ended.unwrap_or_else(|| panic!("{signal} ends the child"));
        assert!(
            lent() && shift() && marked(),
            "{signal}: nothing is given back"
        );

        // The next offhand to post input gives back first, then types.
        let mut next = platform();
        type_each(&mut next, "1");
        assert!(!shift(), "{signal}: Shift is let go");
        assert!(!marked(), "{signal}: the mark is gone");
        assert_eq!(Layout::read(&own).expect("the layout"), before, "{signal}");
        println!(
            "RAN: after {signal} mid-lend, the next offhand let Shift go and gave the key back"
        );
    }
    done(own.conn().destroy_window(window));
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_lend_that_fails_presses_no_key_and_takes_its_announcement_back() {
    if skipped("a lend that fails") {
        return;
    }
    let _turn = turn();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let presses = ChangeWindowAttributesAux::new().event_mask(EventMask::KEY_PRESS);
    done(own.conn().change_window_attributes(window, &presses));
    let before = Layout::read(&own).expect("the layout");
    let person = Person::start(false, PATIENCE).expect("the watch starts");

    // A layout that lists more keysyms to a key than X lets a key be
    // given: the lend of its one key, the server's last spare one, fails.
    let wide = Layout {
        first: *before.spares().last().expect("a spare key"),
        per: 300,
        names: vec![NO_SYMBOL; 300],
    };
    let typed = Typing::lay_out(&wide, 0, "λ", false).expect("laid out on the spare key");
    let mut lends = Lends::default();
    let failed = announced(Some(&person), Some(typed.posts()), || {
        typed.post(&own, &mut lends, None, Duration::ZERO)
    });
    assert_eq!(failed.expect_err("the lend fails").code, ErrorCode::Io);
    assert!(!lends.any());
    assert_eq!(Layout::read(&own).expect("the layout"), before);
    let mark = own.property(own.root, own.atoms._OFFHAND_LENT, 1);
    let mark = mark.expect("the server answers").expect("the root window");
    assert_eq!(mark.value_len, 0, "no mark stays");

    // The announcement was taken back: a press of another program's now
    // counts as input offhand did not post.
    let other = before.key_for(0x61, 0).expect("the layout has the key").0;
    fake(&own, KEY_PRESS_EVENT, other, 0, 0).expect("a press");
    fake(&own, KEY_RELEASE_EVENT, other, 0, 0).expect("a release");
    sleep(EVERY * 10);
    let seen = person.seen().expect("a look");
    assert!(
        seen.latest.is_some(),
        "the press is not taken for offhand's"
    );
    drop(person);
    settled();

    // And the window got that press alone: the spare key was not pressed.
    let asked = own.conn().get_input_focus().expect("a request");
    asked.reply().expect("the server answers");
    let mut pressed = Vec::new();
    while let Some(event) = own.conn().poll_for_event().expect("the connection holds") {
        if let Event::KeyPress(press) = event {
            pressed.push(press.detail);
        }
    }
    assert_eq!(pressed, [other]);
    done(own.conn().destroy_window(window));
    println!("RAN: a lend that failed pressed nothing and left no announcement");
}
