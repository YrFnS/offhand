//! The watch on one key, on the real keyboard. Ignored by default; run by
//! hand with
//! `cargo test -p offhand-windows --test stop_key -- --ignored --nocapture`.
//!
//! Only a person can press a key: the test posts no input, starts nothing
//! and touches no window. It watches Esc, waits, and says what it saw.

#![cfg(windows)]

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, NamedKey};
use offhand_core::platform::Platform;
use offhand_windows::WindowsPlatform;

#[test]
#[ignore = "waits for a person to press Esc twice on the real keyboard"]
fn a_person_presses_esc_twice() {
    // A person who means to press gives themselves time:
    // `OFFHAND_PERSON_SECONDS=60`. Left alone, the test is over in 3 s.
    let seconds = std::env::var("OFFHAND_PERSON_SECONDS")
        .ok()
        .and_then(|seconds| seconds.parse().ok())
        .unwrap_or(3);
    let mut platform =
        WindowsPlatform::new(Duration::from_secs(5)).expect("UI Automation starts on a desktop");
    let esc = Key::Named(NamedKey::Escape);
    let started = platform
        .presses(esc)
        .expect("Windows lets a key be watched");
    assert!(
        started.is_empty(),
        "a watch that just began has seen nothing"
    );

    println!("PERSON NEEDED: press Esc twice, within {seconds} s.");
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut seen = Vec::new();
    while seen.len() < 2 && Instant::now() < deadline {
        sleep(Duration::from_millis(50));
        seen.extend(platform.presses(esc).expect("the watch goes on"));
    }

    assert!(seen.is_sorted(), "presses come oldest first");
    match (seen.first(), seen.last()) {
        (Some(first), Some(last)) if seen.len() >= 2 => println!(
            "RAN: saw {} presses of Esc, {} ms from the first to the last",
            seen.len(),
            last.duration_since(*first).as_millis()
        ),
        (Some(_), _) => {
            println!("NOT VERIFIED: the key was pressed once, not twice, within {seconds} s");
        }
        (None, _) => println!("NOT VERIFIED: nobody pressed the key within {seconds} s"),
    }
}
