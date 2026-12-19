//! Typing on a real X server. Ignored by default; `platform_tests` says
//! how to run them. They post real input, so they run only where
//! `OFFHAND_REQUIRE_DISPLAY` says the display is a virtual one. They need
//! the X server alone: no window manager and no toolkit.
//!
//! A window of the test's own takes the keyboard, and a second connection
//! records each key press the window gets and reads what the key gives
//! from the server's layout as it is when it gets to the press, with Shift
//! as the press says: as an app reads a key. It reads the first group of
//! the layout; `typing_group_tests` types through a second one.

use std::sync::mpsc;
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use offhand_core::actions::Key;
use offhand_core::error::ErrorCode;
use offhand_core::perception::Bounds;
use offhand_core::platform::{InputEvent, InputKey, Modifier, PersonWatch, Platform};
use x11rb::CURRENT_TIME;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt as _, EventMask, InputFocus, KEY_PRESS_EVENT,
    KEY_RELEASE_EVENT, KeyButMask, Window,
};

use crate::LinuxPlatform;
use crate::capture_tests::{done, in_front};
use crate::input::{fake, post};
use crate::keysym::{RETURN, TAB, character, levels};
use crate::lend::Lends;
use crate::platform_tests::{PATIENCE, platform, required, turn, wait_for};
use crate::typing::{Layout, Typing};
use crate::watch::{EVERY, Watch};
use crate::x11::Desktop;

/// The wait after each character in the first test: long enough to tell
/// a text typed with it from one typed without.
const PAUSE: Duration = Duration::from_millis(30);
/// The keysym of Caps Lock.
const CAPS_LOCK: u32 = 0xffe5;

pub(crate) fn skipped(what: &str) -> bool {
    if required() {
        return false;
    }
    println!(
        "NOT VERIFIED: {what}: its test types on the display DISPLAY names, which may be the \
         person's own; set OFFHAND_REQUIRE_DISPLAY on a virtual X server"
    );
    true
}

/// A window of the test's own, in front, that has the keyboard.
pub(crate) fn typed_into(own: &Desktop) -> Window {
    let place = Bounds {
        x: 0,
        y: 0,
        width: 160,
        height: 90,
    };
    let window = in_front(own, place);
    let focus = own
        .conn()
        .set_input_focus(InputFocus::PARENT, window, CURRENT_TIME);
    done(focus);
    window
}

/// What a key press gives, read from the layout now: the character, a
/// line break for Return and a tab for Tab. None for a key that gives no
/// character, as Shift.
fn given(conn: &impl Connection, code: u8, state: KeyButMask) -> Option<char> {
    let asked = conn.get_keyboard_mapping(code, 1).expect("a request");
    let names = asked.reply().expect("the server lists the key").keysyms;
    let level = usize::from(state.contains(KeyButMask::SHIFT));
    match levels(&names, 0)[level] {
        RETURN => Some('\n'),
        TAB => Some('\t'),
        keysym => character(keysym),
    }
}

/// Records the characters of the first `count` key presses on `window`
/// that give one, on a connection of its own. It gets to each press
/// `late`: that long after the press arrived.
pub(crate) fn recorder(window: Window, count: usize, late: Duration) -> JoinHandle<String> {
    let (ready, started) = mpsc::channel();
    let recording = thread::spawn(move || {
        let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
        let conn = own.conn();
        let keys = ChangeWindowAttributesAux::new().event_mask(EventMask::KEY_PRESS);
        done(conn.change_window_attributes(window, &keys));
        ready.send(()).expect("the test waits");
        let (mut seen, deadline) = (String::new(), Instant::now() + PATIENCE);
        while seen.chars().count() < count && Instant::now() < deadline {
            match conn.poll_for_event().expect("the connection holds") {
                Some(Event::KeyPress(press)) => {
                    sleep(late);
                    seen.extend(given(conn, press.detail, press.state));
                }
                Some(_) => {}
                // The connection reads what the server sent when it waits
                // for an answer.
                None => {
                    sleep(Duration::from_micros(100));
                    let asked = conn.get_input_focus().expect("a request");
                    asked.reply().expect("the server answers");
                }
            }
        }
        seen
    });
    started.recv().expect("the recorder starts");
    recording
}

/// Types `text` as core does in drive mode: one event to a character.
pub(crate) fn type_each(platform: &mut LinuxPlatform, text: &str) {
    for c in text.chars() {
        let event = InputEvent::Text(c.to_string());
        let typed = platform.input(&event);
        typed.unwrap_or_else(|error| panic!("{c:?} types: {error:?}"));
    }
}

/// A connection to keep for the whole of a test, taken once the X server
/// answers one. The server starts anew when its last connection closes,
/// as the last one of the test before this just did, and on a busy
/// machine a connection that comes meanwhile is reset. With this one kept,
/// no other connection of the test is the server's last.
pub(crate) fn kept() -> Desktop {
    let kept = wait_for(|| Desktop::open(PATIENCE).ok());
    kept.expect("an X server answers at DISPLAY")
}

/// Waits for a watch that was just dropped to close its connection, with
/// one of the test's still open: the X server starts anew when its last
/// connection closes, and the next test must not connect into that.
pub(crate) fn settled() {
    sleep(EVERY * 10);
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn typed_text_arrives_as_typed_whatever_the_layout_and_the_layout_is_given_back() {
    if skipped("typing") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let mut platform = platform();
    platform.set_typing_pause(PAUSE);
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let before = Layout::read(&own).expect("the layout");
    let text = "Hello, wörld! é λ ع 😀\tA~\n";
    let count = u32::try_from(text.chars().count()).expect("a short text");
    let recording = recorder(window, text.chars().count(), Duration::ZERO);
    let watch = platform.person_input(PersonWatch::Start { moves: true });
    watch.expect("the watch starts").expect("a watch runs");

    let began = Instant::now();
    type_each(&mut platform, text);
    // The wait follows each character, an ordinary one too.
    assert!(began.elapsed() >= PAUSE * count, "{:?}", began.elapsed());

    assert_eq!(recording.join().expect("the recorder ends"), text);
    // Every press, of Shift and of a lent key too, was announced.
    sleep(EVERY * 10);
    let seen = platform.person_input(PersonWatch::Look).expect("a look");
    assert_eq!(seen.expect("a watch runs").latest, None, "own input only");
    // The lent keys are given back where the batch ends.
    let lent = |now: Layout| {
        let changed = |code: &u8| now.of(*code) != before.of(*code);
        before
            .spares()
            .into_iter()
            .filter(changed)
            .collect::<Vec<_>>()
    };
    let first = lent(Layout::read(&own).expect("the layout"));
    assert_eq!(first.len(), 5, "a key for each of ö, é, λ, ع and 😀");
    _ = platform.person_input(PersonWatch::End);
    assert_eq!(Layout::read(&own).expect("the layout"), before);
    // The next lend takes none of them: a reader still behind reads
    // nothing for a press of theirs, and not this character.
    type_each(&mut platform, "λ");
    let next = lent(Layout::read(&own).expect("the layout"));
    assert!(next.len() == 1 && !first.contains(&next[0]), "{next:?}");
    drop(platform);
    assert_eq!(Layout::read(&own).expect("the layout"), before);
    settled();
    done(own.conn().destroy_window(window));
    println!(
        "RAN: {} characters typed on this X server, the layout given back",
        text.chars().count()
    );
}

/// Turns Caps Lock off at the end of the test, however it ends.
struct Unlock<'a> {
    own: &'a Desktop,
    caps: u8,
}

impl Unlock<'_> {
    fn locked(&self) -> bool {
        let asked = self.own.conn().query_pointer(self.own.root).expect("asks");
        let mask = asked.reply().expect("the server answers").mask;
        mask.contains(KeyButMask::LOCK)
    }

    fn tap(&self) {
        fake(self.own, KEY_PRESS_EVENT, self.caps, 0, 0).expect("a press");
        fake(self.own, KEY_RELEASE_EVENT, self.caps, 0, 0).expect("a release");
    }
}

impl Drop for Unlock<'_> {
    fn drop(&mut self) {
        if self.locked() {
            self.tap();
        }
    }
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_modifier_held_or_caps_lock_on_a_letter_types_nothing() {
    if skipped("typing with a modifier held") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let before = Layout::read(&own).expect("the layout");
    let refused = |platform: &mut LinuxPlatform, text: &str| {
        let typed = platform.input(&InputEvent::Text(text.to_owned()));
        typed.expect_err("refused").code
    };

    // Another client holds Shift, as a person's hand would.
    let shift = InputKey::Modifier(Modifier::Shift);
    post(&own, &InputEvent::KeyDown(shift)).expect("the other client holds Shift");
    let held = refused(&mut platform, "1");
    post(&own, &InputEvent::KeyUp(shift)).expect("lets go");
    assert_eq!(held, ErrorCode::Refused);

    let caps = before
        .key_for(CAPS_LOCK, 0)
        .expect("the layout has Caps Lock")
        .0;
    let unlock = Unlock { own: &own, caps };
    unlock.tap();
    assert!(unlock.locked(), "Caps Lock is on");
    assert_eq!(refused(&mut platform, "a"), ErrorCode::Refused);
    assert_eq!(refused(&mut platform, "λ"), ErrorCode::Refused);
    // A digit and an Arabic letter have no case.
    type_each(&mut platform, "1ع");
    drop(unlock);

    // The key lent to the Arabic letter is given back when the platform
    // is dropped.
    drop(platform);
    assert_eq!(Layout::read(&own).expect("the layout"), before);
    done(own.conn().destroy_window(window));
    println!("RAN: typing refused with Shift held, and with Caps Lock on for a letter");
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn the_watch_on_the_stop_key_sees_no_press_of_a_character_typed_on_that_key() {
    if skipped("typing a character that is on the stop key") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let stop = Key::Char('a');
    let first = platform.presses(stop).expect("the watch starts");
    assert_eq!(first, [], "the first call only starts the watch");
    sleep(EVERY * 10);

    type_each(&mut platform, &"a".repeat(300));
    sleep(EVERY * 10);
    let seen = platform.presses(stop).expect("the watch runs");
    assert_eq!(seen.len(), 0, "typed presses are offhand's own");

    // The watch still sees a press that typing did not make.
    let code = Layout::read(&own).expect("the layout").key_for(0x61, 0);
    let code = code.expect("the layout has the key").0;
    fake(&own, KEY_PRESS_EVENT, code, 0, 0).expect("a press");
    sleep(EVERY * 10);
    fake(&own, KEY_RELEASE_EVENT, code, 0, 0).expect("a release");
    sleep(EVERY * 10);
    assert_eq!(platform.presses(stop).expect("the watch runs").len(), 1);
    drop(platform);
    settled();
    done(own.conn().destroy_window(window));
    println!("RAN: 300 typed presses of the stop key's character, none seen by its watch");
}

#[test]
#[ignore = "needs a virtual X server; see platform_tests"]
fn a_character_on_the_stop_key_is_not_typed_while_its_watch_may_look() {
    if skipped("typing on the stop key while its watch looks") {
        return;
    }
    let _turn = turn();
    let _kept = kept();
    let own = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let typist = Desktop::open(PATIENCE).expect("an X server answers at DISPLAY");
    let window = typed_into(&own);
    let presses = ChangeWindowAttributesAux::new().event_mask(EventMask::KEY_PRESS);
    done(own.conn().change_window_attributes(window, &presses));
    let pressed = || {
        let asked = own.conn().get_input_focus().expect("a request");
        asked.reply().expect("the server answers");
        let events = std::iter::from_fn(|| own.conn().poll_for_event().expect("it holds"));
        events
            .filter(|event| matches!(event, Event::KeyPress(_)))
            .count()
    };
    let layout = Layout::read(&own).expect("the layout");
    let code = layout.key_for(0x61, 0).expect("a key gives a").0;
    let watch = Watch::start(Key::Char('a'), PATIENCE).expect("the watch starts");
    let typed = Typing::lay_out(&layout, 0, "a", false).expect("laid out");
    let mut lends = Lends::default();

    // As long as the watch may look, which this test stands in for by
    // keeping its lock, the key is not pressed.
    let looking = watch.own(code).expect("the key it watches");
    thread::scope(|scope| {
        // A connection is one thread's: the typing thread takes its own.
        let (typed, watch, lends) = (&typed, &watch, &mut lends);
        let typing = scope.spawn(move || typed.post(&typist, lends, Some(watch), Duration::ZERO));
        sleep(EVERY * 10);
        let early = pressed();
        drop(looking);
        let typed = typing.join().expect("the typing ends");
        typed.expect("typed once the watch has stopped looking");
        assert_eq!(early, 0, "pressed while the watch could look");
    });
    assert_eq!(pressed(), 1, "typed after");
    sleep(EVERY * 10);
    assert_eq!(watch.take().expect("the watch runs").len(), 0);
    drop(watch);
    settled();
    done(own.conn().destroy_window(window));
    println!("RAN: a character on the stop key waited for the watch's lock");
}
