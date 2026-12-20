//! When lent keys are given back, on a real X server: not before the
//! settle time has passed since one was last pressed, with no wait where
//! none is lent, never a key another program has changed since, and not
//! from under a `key` line that holds one down. Ignored by default;
//! `platform_tests` says how to run them. They post real input, so they
//! run only where `OFFHAND_REQUIRE_DISPLAY` says the display is a virtual
//! one. They need the X server alone, and one of them `setxkbmap`.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, NamedKey};
use offhand_core::platform::{InputEvent, InputKey, Modifier, PersonWatch, Platform};
use x11rb::protocol::xproto::ConnectionExt as _;

use crate::LinuxPlatform;
use crate::capture_tests::done;
use crate::keysym::{NO_SYMBOL, is_lent, lent};
use crate::mark_live_tests::mark_of;
use crate::platform_tests::{PATIENCE, platform, turn};
use crate::typing::Layout;
use crate::typing_group_tests::Layouts;
use crate::typing_live_tests::{kept, recorder, settled, skipped, type_each, typed_into};
use crate::x11::Desktop;

/// The settle time of these tests: long enough to tell a wait for it
/// from none on a machine that is busy.
const SETTLE: Duration = Duration::from_millis(400);
/// How long after a press the slow reader gets to it: eight times the
/// default wait after a character.
const LATE: Duration = Duration::from_millis(40);

/// Ends the batch, and says how long that took.
fn end(platform: &mut LinuxPlatform) -> Duration {
    let began = Instant::now();
    let ended = platform.person_input(PersonWatch::End);
    assert!(ended.expect("the batch ends").is_none());
    began.elapsed()
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_slow_reader_reads_the_lent_keys_that_a_batch_or_a_key_line_ends_on() {
    if skipped("typing to a slow reader where a batch ends") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let mut platform = platform();
    platform.set_typing_settle(SETTLE);
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let before = Layout::read(&own).expect("the layout");
    let layout = || Layout::read(&own).expect("the layout");

    // The batch ends right after its last character, a lent one.
    let recording = recorder(window, 3, LATE);
    type_each(&mut platform, "aλé");
    let waited = end(&mut platform);
    assert_eq!(layout(), before, "given back where the batch ends");
    assert_eq!(recording.join().expect("the recorder ends"), "aλé");
    assert!(waited >= SETTLE * 3 / 4, "{waited:?}");

    // A key line follows the lent characters at once: it is posted with
    // the keys still lent, and waits for nothing.
    let enter = InputKey::Key(Key::Named(NamedKey::Enter));
    let recording = recorder(window, 4, LATE);
    type_each(&mut platform, "aλé");
    let began = Instant::now();
    let pressed = platform.input(&InputEvent::KeyDown(enter));
    pressed
        .and_then(|()| platform.input(&InputEvent::KeyUp(enter)))
        .expect("Enter is pressed");
    let posted = began.elapsed();
    assert_ne!(layout(), before, "still lent after the key line");
    assert!(posted < SETTLE / 2, "{posted:?}");
    assert_eq!(recording.join().expect("the recorder ends"), "aλé\n");
    end(&mut platform);
    assert_eq!(layout(), before);

    // Nothing waits where no key was lent, or where the time has passed.
    type_each(&mut platform, "ab");
    let none = end(&mut platform);
    assert!(none < SETTLE / 2, "{none:?}");
    type_each(&mut platform, "λ");
    sleep(SETTLE);
    let passed = end(&mut platform);
    assert!(passed < SETTLE / 2, "{passed:?}");
    assert_eq!(layout(), before);

    drop(platform);
    done(own.conn().destroy_window(window));
    println!(
        "RAN: a reader {LATE:?} late read every lent key before a batch end and before Enter; \
         the end waited {waited:?} of {SETTLE:?} with a key lent, {none:?} with none"
    );
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn lent_keys_are_given_back_by_a_settled_event_that_is_not_text_and_where_a_batch_starts() {
    if skipped("giving lent keys back") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let mut platform = platform();
    platform.set_typing_settle(SETTLE);
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let before = Layout::read(&own).expect("the layout");
    let layout = || Layout::read(&own).expect("the layout");
    let shift = InputKey::Modifier(Modifier::Shift);
    let tap = |platform: &mut LinuxPlatform| {
        let down = platform.input(&InputEvent::KeyDown(shift));
        let layout = layout();
        let up = platform.input(&InputEvent::KeyUp(shift));
        down.and(up).expect("Shift is pressed and let go");
        layout
    };

    // An event that is not text leaves the keys lent while their settle
    // time runs, and gives them back before it is posted once it is over.
    type_each(&mut platform, "λ");
    assert_ne!(tap(&mut platform), before, "still lent");
    sleep(SETTLE);
    assert_eq!(tap(&mut platform), before, "given back");

    // A batch that starts gives back what an earlier one left, and waits
    // for its settle time.
    type_each(&mut platform, "λ");
    assert_ne!(layout(), before);
    let began = Instant::now();
    let watch = platform.person_input(PersonWatch::Start { moves: false });
    watch.expect("the batch starts").expect("a watch runs");
    let waited = began.elapsed();
    assert_eq!(layout(), before, "given back where a batch starts");
    assert!(waited >= SETTLE * 3 / 4, "{waited:?}");
    end(&mut platform);

    drop(platform);
    settled();
    done(own.conn().destroy_window(window));
    println!("RAN: lent keys given back by a settled key event and by a batch start");
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_lent_key_another_program_changed_is_left_to_it_and_its_character_lent_anew() {
    if skipped("a lent key that another program changes") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let before = Layout::read(&own).expect("the layout");
    let layout = || Layout::read(&own).expect("the layout");
    let per = u8::try_from(before.per).expect("a key lists few keysyms");
    let lambda = 0x0100_03bb;
    // The spare key that lists `λ` now.
    let lent_key = || {
        let (now, spares) = (layout(), before.spares());
        let lent = |code: &u8| now.of(*code).is_some_and(|names| is_lent(names, lambda));
        spares.into_iter().find(lent).expect("a key is lent λ")
    };
    // Another program gives the key `code` the letter b, or nothing.
    let change = |code: u8, names: &[u32]| {
        let sent = own.conn().change_keyboard_mapping(1, code, per, names);
        sent.expect("a request").check().expect("the key changes");
    };
    let (letter, nothing) = (lent(before.per, 0x62), vec![NO_SYMBOL; before.per]);
    let is_letter = |code: u8| layout().of(code).is_some_and(|names| is_lent(names, 0x62));

    // Changed after its last press: the give-back leaves it as it is.
    type_each(&mut platform, "λ");
    let first = lent_key();
    change(first, &letter);
    _ = platform.person_input(PersonWatch::End);
    assert!(is_letter(first), "not emptied: it is that program's now");
    change(first, &nothing);
    assert_eq!(layout(), before);

    // Changed between two presses: the character is lent another key,
    // and is not typed on the key that gives a letter now.
    type_each(&mut platform, "λ");
    let second = lent_key();
    change(second, &letter);
    let recording = recorder(window, 1, Duration::ZERO);
    type_each(&mut platform, "λ");
    assert_eq!(recording.join().expect("the recorder ends"), "λ");
    assert_ne!(lent_key(), second);
    _ = platform.person_input(PersonWatch::End);
    assert!(is_letter(second), "left to that program");
    change(second, &nothing);
    assert_eq!(layout(), before);

    drop(platform);
    done(own.conn().destroy_window(window));
    println!("RAN: a lent key another program changed was left to it");
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_key_line_lets_go_of_the_lent_key_it_pressed_once_the_settle_time_is_over() {
    if skipped("a key line that holds a lent key down") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    // No key of the Russian layout gives `a`: a typed `a` is lent one, and
    // while it is lent a `key a` line finds that key and no other.
    let _layouts = Layouts::set("ru");
    let mut platform = platform();
    // Long enough to tell a wait of half of it from one of all of it.
    let settle = SETTLE * 2;
    platform.set_typing_settle(settle);
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let before = Layout::read(&own).expect("the layout");
    let layout = || Layout::read(&own).expect("the layout");
    assert!(before.key_for(0x61, 0).is_none(), "a key gives a");
    let spare = *before.spares().last().expect("a spare key");
    let down = || {
        let asked = own.conn().query_keymap().expect("a request");
        let keys = asked.reply().expect("the server answers").keys;
        let down = |code: u8| keys[usize::from(code / 8)] & (1 << (code % 8)) != 0;
        (u8::MIN..=u8::MAX)
            .filter(|code| down(*code))
            .collect::<Vec<u8>>()
    };
    let (a, shift) = (
        InputKey::Key(Key::Char('a')),
        InputKey::Modifier(Modifier::Shift),
    );
    let me = std::process::id();

    // The settle time ends while the key line holds the lent key down.
    type_each(&mut platform, "a");
    let pressed = platform.input(&InputEvent::KeyDown(a));
    pressed.expect("the key line presses the lent key");
    assert_eq!(down(), vec![spare]);
    let marked = mark_of(&own, me);
    sleep(settle * 3 / 2);
    let released = platform.input(&InputEvent::KeyUp(a));
    assert_eq!(down(), Vec::<u8>::new(), "the key is let go: {released:?}");
    released.expect("the key line lets go of the key");
    assert_ne!(layout(), before, "not given back from under the line");
    // While it was down the mark said so, for the offhand that comes
    // after one that was killed there.
    let held = vec![0, spare.into(), spare.into(), 0x61];
    assert_eq!(marked, Some(held), "in the mark while down");
    end(&mut platform);
    assert_eq!((layout(), mark_of(&own, me)), (before.clone(), None));

    // The settle time starts anew where a key line presses a lent key:
    // an event that comes later than that time after the typed press,
    // and sooner after the line's, leaves the key lent.
    type_each(&mut platform, "a");
    sleep(settle * 3 / 5);
    let pressed = platform.input(&InputEvent::KeyDown(a));
    let released = platform.input(&InputEvent::KeyUp(a));
    pressed
        .and(released)
        .expect("the key line presses the lent key");
    sleep(settle * 3 / 5);
    let tapped = platform.input(&InputEvent::KeyDown(shift));
    let lent = layout();
    let tapped = tapped.and(platform.input(&InputEvent::KeyUp(shift)));
    tapped.expect("Shift is pressed and let go");
    assert_ne!(lent, before, "still lent after the key line's press");
    end(&mut platform);

    // The next batch starts with nothing down and nothing lent.
    let watch = platform.person_input(PersonWatch::Start { moves: false });
    watch.expect("the batch starts").expect("a watch runs");
    assert_eq!(
        down(),
        Vec::<u8>::new(),
        "the next batch leaves no key down"
    );
    assert_eq!((layout(), mark_of(&own, me)), (before, None));
    end(&mut platform);

    drop(platform);
    settled();
    done(own.conn().destroy_window(window));
    println!("RAN: a key line let go of the lent key it pressed after its settle time");
}
