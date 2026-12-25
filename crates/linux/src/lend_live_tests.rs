//! Lent keys on a real X server: a reader slower than the wait after each
//! character, an offhand killed while a key is lent and Shift is held,
//! and a lend that fails. `mark_live_tests` kills more of them. Ignored by default; `platform_tests` says how
//! to run them. They post real input, so they run only where
//! `OFFHAND_REQUIRE_DISPLAY` says the display is a virtual one. They need
//! the X server alone, and `kill`.

use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::platform::{InputEvent, PersonWatch, Platform};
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
use crate::mark_live_tests::mark_of;
use crate::person::Person;
use crate::platform_tests::{PATIENCE, Started, platform, turn, wait_for};
use crate::typing::{Layout, Typing};
use crate::typing_live_tests::{kept, recorder, settled, skipped, type_each, typed_into};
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
    let _kept = kept();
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

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_slow_reader_reads_a_text_with_more_lent_characters_than_there_are_spare_keys() {
    if skipped("typing more lent characters than there are spare keys") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let before = Layout::read(&own).expect("the layout");
    let spares = before.spares().len();
    // Twice as many Chinese characters, each another one. The reader falls
    // further behind with each, by less than the settle time in all.
    let count = spares * 2;
    let text: String = ('\u{4e00}'..).take(count).collect();
    let behind = LATE * u32::try_from(count).expect("a few keys");
    platform.set_typing_settle(behind * 3 / 2);
    let recording = recorder(window, count, LATE);
    let began = Instant::now();
    type_each(&mut platform, &text);
    let typed = began.elapsed();
    assert_eq!(recording.join().expect("the recorder ends"), text);

    drop(platform);
    assert_eq!(Layout::read(&own).expect("the layout"), before);
    done(own.conn().destroy_window(window));
    println!(
        "RAN: {count} lent characters on {spares} spare keys typed in {typed:?} and read as \
         typed by a reader up to {behind:?} behind"
    );
}

/// Set for the child of the test below, which waits to be killed, and
/// says what it does first: `shift`, or `key`.
const CHILD: &str = "OFFHAND_TEST_LENDS_AND_WAITS";
const THIS: &str =
    "lend_live_tests::what_a_killed_offhand_left_lent_and_held_is_given_back_by_the_next_one";

/// A child of this test program that does `does` and waits to be killed:
/// `shift` lends the last spare key an Arabic letter and holds Shift, and
/// `key` presses the key of `a` as a typed character's and holds it.
pub(crate) fn waiting(does: &str) -> Started {
    let child = Command::new(std::env::current_exe().expect("this program"))
        .args(["--ignored", "--exact", THIS, "--nocapture"])
        .env(CHILD, does)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    Started(child.expect("the child starts"))
}

/// Stops a child of the tests with the signal `signal` of `kill`.
pub(crate) fn kill(child: &mut Started, signal: &str) {
    let id = child.0.id().to_string();
    let killed = Command::new("kill").args([signal, &id]).status();
    assert!(killed.expect("kill runs").success(), "{signal}");
    let ended = wait_for(|| child.0.try_wait().ok().flatten());
    ended.unwrap_or_else(|| panic!("{signal} ends the child"));
}

/// What the child does, and never returns: no guard runs when the
/// process is killed.
fn do_and_wait(does: &str) -> ! {
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let layout = Layout::read(&own).expect("the layout");
    let mut lends = Lends::default();
    let (place, key) = if does == "key" {
        (1, layout.key_for(0x61, 0).expect("a key gives a").0)
    } else {
        let lent = lends.lend(&own, &layout.spares(), layout.per, AIN);
        lent.expect("a key is lent");
        (0, layout.key_for(SHIFT_L, 0).expect("a Shift key").0)
    };
    let _held = lends.press(&own, place, key).expect("the key goes down");
    loop {
        sleep(PATIENCE);
    }
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn what_a_killed_offhand_left_lent_and_held_is_given_back_by_the_next_one() {
    if let Ok(does) = std::env::var(CHILD) {
        do_and_wait(&does);
    }
    if skipped("giving back what a killed offhand left") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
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
    // An offhand that has posted input already: it looks for what a
    // killed one left where its next batch starts.
    let mut posted = platform();
    type_each(&mut posted, "1");

    for signal in ["-TERM", "-INT", "-KILL"] {
        let mut child = waiting("shift");
        let id = child.0.id();
        let marked = || mark_of(&own, id).is_some();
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

        kill(&mut child, signal);
        assert!(
            lent() && shift() && marked(),
            "{signal}: nothing is given back"
        );

        if signal == "-TERM" {
            // A new offhand gives back before the first input it posts.
            let mut next = platform();
            type_each(&mut next, "1");
        } else {
            // One that has posted before gives back where a batch starts.
            let began = posted.person_input(PersonWatch::Start { moves: false });
            began.expect("the batch starts").expect("a watch runs");
            _ = posted.person_input(PersonWatch::End);
        }
        assert!(!shift(), "{signal}: Shift is let go");
        assert_eq!(mark_of(&own, id), None, "{signal}: the mark is gone");
        assert_eq!(Layout::read(&own).expect("the layout"), before, "{signal}");
        println!(
            "RAN: after {signal} mid-lend, the next offhand let Shift go and gave the key back"
        );
    }
    drop(posted);
    settled();
    done(own.conn().destroy_window(window));
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_lend_that_fails_presses_no_key_and_takes_its_announcement_back() {
    if skipped("a lend that fails") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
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
    let failed = failed.expect_err("the lend fails");
    assert_eq!(failed.code, ErrorCode::Io);
    let said = "so offhand did not type `λ`; a type line is typed one character at a time";
    assert!(failed.message.contains(said), "{}", failed.message);
    assert!(!lends.any());
    assert_eq!(Layout::read(&own).expect("the layout"), before);
    assert_eq!(mark_of(&own, std::process::id()), None, "no mark stays");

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
