//! A key that offhand holds while it is told to end, on a real X server.
//! `window_control_tests` runs this, on a display that nobody uses.

use std::os::unix::process::ExitStatusExt as _;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::ErrorCode;
use offhand_core::platform::{InputEvent, InputKey, PersonWatch, Platform as _};
use x11rb::protocol::xproto::ConnectionExt as _;

use crate::input::keycode;
use crate::lend_live_tests::kill;
use crate::platform_tests::{PATIENCE, Started, platform, wait_for};
use crate::x11::Desktop;

/// Set for the child, which holds `KEY` until it is told to end.
const CHILD: &str = "OFFHAND_TEST_HOLDS_A_KEY";
const KEY: InputKey = InputKey::Key(Key::Char('w'));

/// What the child does: as a batch whose `hold w` a `wait` follows, it looks
/// at the stop key until that says no, then lets go.
pub(crate) fn holds_until_told_to_end() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let stop_key = Key::Named(NamedKey::Escape);
    let mut platform = platform();
    let watch = PersonWatch::Start { moves: true };
    platform.person_input(watch).expect("a watch");
    platform.presses(stop_key).expect("a watch on the stop key");
    platform.input(&InputEvent::KeyDown(KEY)).expect("down");
    // Longer than a key is down before it repeats.
    sleep(Duration::from_millis(1200));
    let seen = platform.person_input(PersonWatch::Look).expect("a look");
    let seen = seen.expect("the watch runs");
    assert!(seen.latest.is_none() && !seen.blind, "a repeat is nobody's");
    println!("holds");
    let until = Instant::now() + PATIENCE;
    let told = loop {
        if let Err(told) = platform.presses(stop_key) {
            break told;
        }
        assert!(Instant::now() < until, "nobody told it to end");
        sleep(Duration::from_millis(20));
    };
    assert_eq!(told.code, ErrorCode::Refused);
    platform.input(&InputEvent::KeyUp(KEY)).expect("up");
    unreachable!("the signal ends it with the last release");
}

/// `test` is the test that runs this, which the child is started as.
pub(crate) fn a_held_key_goes_up_when_offhand_is_told_to_end(test: &str) {
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let code = keycode(&own, KEY).expect("the layout has a w");
    let held = || {
        let asked = own.conn().query_keymap().expect("asked");
        let keys = asked.reply().expect("which keys are down").keys;
        keys[usize::from(code / 8)] & (1 << (code % 8)) != 0
    };
    for (signal, number) in [("-INT", 2), ("-TERM", 15)] {
        assert!(!held());
        let child = Command::new(std::env::current_exe().expect("this program"))
            .args(["--ignored", "--exact", test, "--nocapture"])
            .env(CHILD, "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut child = Started(child.expect("the child starts"));
        wait_for(|| held().then_some(())).expect("the key goes down");
        // Past its look at the watch.
        sleep(Duration::from_millis(1500));
        assert!(held(), "it holds on");
        kill(&mut child, signal);
        let status = child.0.wait().expect("it ended");
        assert_eq!(status.signal(), Some(number), "{status}");
        assert!(!held(), "{signal}");
    }
    println!("RAN: a held key was let go of by an offhand that SIGINT and SIGTERM ended");
}
