//! The question to the person at the machine, on a real desktop with a
//! person at it. Ignored by default; run by hand, under an X11 session or
//! XWayland (`DISPLAY` set), with
//! `OFFHAND_PERSON_SECONDS=60 cargo test -p offhand-linux --test dialog --
//! --ignored --nocapture`.
//!
//! Nothing here answers the window: no input is posted to it. A person
//! clicks Yes with the mouse. Without a person the test prints
//! `NOT VERIFIED` and passes, and so it proves nothing about a yes: under a
//! virtual server only XTEST and `SendEvent` can click, and the window
//! refuses both (`crates/linux/src/dialog_live_tests.rs`).

#![cfg(target_os = "linux")]

use std::time::Duration;

use offhand_core::platform::{Answer, Platform};
use offhand_linux::LinuxPlatform;

#[test]
#[ignore = "waits for a person to click Yes in the question window on the real desktop"]
fn a_person_says_yes() {
    // A person who means to answer gives themselves time:
    // `OFFHAND_PERSON_SECONDS=60`. Left alone, the window is gone in 3 s.
    let seconds = std::env::var("OFFHAND_PERSON_SECONDS")
        .ok()
        .and_then(|seconds| seconds.parse().ok())
        .unwrap_or(3);
    let mut platform = LinuxPlatform::new(Duration::from_secs(5))
        .expect("an X server answers at DISPLAY; run this on an X11 or XWayland desktop");
    println!(
        "PERSON NEEDED: click Yes, with the mouse, in the window titled \"offhand: a question \
         for you\", within {seconds} s."
    );
    let question = "offhand's own test. Click Yes with the mouse to say yes; No, or no answer, \
                    is a no. Nothing else happens.";
    match platform.confirm(question, Duration::from_secs(seconds)) {
        Ok(Answer::Yes) => println!("RAN: a person clicked Yes in the question window"),
        Ok(Answer::No) => println!("NOT VERIFIED: the person said no"),
        Ok(Answer::TimedOut) => println!("NOT VERIFIED: nobody answered within {seconds} s"),
        Err(error) => panic!("the window could not be shown: {error}"),
    }
}
